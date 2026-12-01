use std::collections::HashMap;

use rusqlite::{params, Connection};
use yrs::{Doc, OffsetKind, Options, ReadTxn, Text, Transact, XmlFragment, XmlOut};

use super::document_file_references::{DOCUMENT_PROSEMIRROR_COLLECTION, FILE_EMBED_NODE};
use crate::{from_i64, to_i64, validate_locator, StoreError};

const DOCUMENT_LEAF_NODES: [&str; 2] = ["hard_break", FILE_EMBED_NODE];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DocumentCharacterCount {
    through_sequence: u64,
    row_count: u64,
    row_bytes: u64,
    characters: u64,
}

pub(crate) type DocumentCharacterCounts = HashMap<(String, String), DocumentCharacterCount>;

pub(crate) fn refuse_local_document_growth_past_ceiling_in_connection(
    connection: &mut Connection,
    counts: &mut DocumentCharacterCounts,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    update_bytes: &[u8],
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    let key = (scope_id.as_str().to_string(), stream_id.to_string());
    let known = counts.get(&key).copied().unwrap_or_default();
    let transaction = connection.transaction()?;
    let (row_count, row_bytes, later_bytes) = transaction.query_row(
        "SELECT COUNT(CASE WHEN sequence <= ?3 THEN 1 END),
                COALESCE(SUM(CASE WHEN sequence <= ?3 THEN length(update_bytes) END), 0),
                COALESCE(SUM(CASE WHEN sequence > ?3 THEN length(update_bytes) END), 0)
         FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2
           AND ydoc_composition_quarantine_reason IS NULL",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(known.through_sequence, crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionWriteKnownThroughSequence)?
        ],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        },
    )?;
    let upper_bound = (from_i64(row_count, crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionReadRowCount)? == known.row_count
        && from_i64(row_bytes, crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionReadRowBytes)? == known.row_bytes)
        .then(|| {
            known
                .characters
                .checked_add((match u64::try_from(later_bytes) { Ok(value) => Some(value), Err(std::num::TryFromIntError { .. }) => None })?)?
                .checked_add((match u64::try_from(update_bytes.len()) { Ok(value) => Some(value), Err(std::num::TryFromIntError { .. }) => None })?)
        })
        .flatten();
    if upper_bound.is_some_and(|bound| bound <= facets_sync::DOCUMENT_MERGED_CHARACTER_CEILING) {
        transaction.commit()?;
        return Ok(());
    }
    let rows = crate::load_updates_through_sequence(&transaction, scope_id, stream_id, None)?;
    transaction.commit()?;

    let doc = Doc::with_options(Options {
        offset_kind: OffsetKind::Utf16,
        ..Options::default()
    });
    for row in &rows {
        doc.transact_mut()
            .apply_update(super::opaque_updates::decode_ydoc_update(
                &row.update_bytes,
            )?)
            .map_err(
                |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                },
            )?;
    }
    let before = document_characters(&doc.transact());
    if let Some(last) = rows
        .last()
        .filter(|_| !doc.transact().has_missing_updates())
    {
        let row_bytes = rows.iter().try_fold(0_u64, |total, row| {
            total
                .checked_add(
                    u64::try_from(row.update_bytes.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionCheckTotal, prior_cause: None })?,
                )
                .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionCheckRowUpdateBytesLen, prior_cause: None })
        })?;
        counts.insert(
            key,
            DocumentCharacterCount {
                through_sequence: last.sequence,
                row_count: u64::try_from(rows.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentCharacterCountRefuseLocalDocumentGrowthPastCeilingInConnectionCheckRowsLen, prior_cause: None })?,
                row_bytes,
                characters: before,
            },
        );
    }
    doc.transact_mut()
        .apply_update(super::opaque_updates::decode_ydoc_update(update_bytes)?)
        .map_err(
            |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            },
        )?;
    let after = document_characters(&doc.transact());
    if after > facets_sync::DOCUMENT_MERGED_CHARACTER_CEILING && after > before {
        return Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::DocumentFull,
            cause: crate::StoreSyncGateCause::Direct,
        });
    }
    Ok(())
}

fn document_characters<T: ReadTxn>(transaction: &T) -> u64 {
    let Some(fragment) = transaction.get_xml_fragment(DOCUMENT_PROSEMIRROR_COLLECTION) else {
        return 0;
    };
    fragment
        .successors(transaction)
        .map(|node| match node {
            XmlOut::Text(text) => u64::from(text.len(transaction)),
            XmlOut::Element(element) if DOCUMENT_LEAF_NODES.contains(&element.tag().as_ref()) => 1,
            XmlOut::Element(_) => 2,
            XmlOut::Fragment(_) => 0,
        })
        .sum()
}
