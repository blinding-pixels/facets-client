use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, Transaction};
use yrs::{
    updates::decoder::Decode, Any, Doc, Map, Out, ReadTxn, Transact, Update, Xml, XmlFragment,
    XmlOut,
};

use crate::{to_i64, StoreError, SyncOutboxFileLink, SyncOutboxFileLinkKind};

const SINGLE_STRING_ATTRIBUTE_VALUE_OF_FILE_ID_LEN_V1: &[u8] = b"\x01\x77\x40";
const FILE_ID_HEX_LEN: usize = 64;

pub(crate) const DOCUMENT_META_COLLECTION: &str = "document.meta";
pub(crate) const DOCUMENT_PROSEMIRROR_COLLECTION: &str = "document.prosemirror";
pub(super) const FILE_EMBED_NODE: &str = "file_embed";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocumentFileUse {
    pub title: Option<String>,
    pub file_ids: BTreeSet<String>,
}

pub fn document_file_use_in_ydoc_state(state: &[u8]) -> Result<DocumentFileUse, StoreError> {
    let doc = Doc::new();
    doc.transact_mut()
        .apply_update(
            Update::decode_v1(state).map_err(|error| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::DocumentFileUseRead(
                    crate::StoreYdocReadFailure::from_read_error(&error),
                ),
            })?,
        )
        .map_err(
            |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            },
        )?;
    let transaction = doc.transact();
    let title = transaction
        .get_map(DOCUMENT_META_COLLECTION)
        .and_then(|meta| match meta.get(&transaction, "title") {
            Some(Out::Any(Any::String(title))) if !title.trim().is_empty() => {
                Some(title.to_string())
            }
            _ => None,
        });
    let mut file_ids = BTreeSet::new();
    if let Some(fragment) = transaction.get_xml_fragment(DOCUMENT_PROSEMIRROR_COLLECTION) {
        for node in fragment.successors(&transaction) {
            let XmlOut::Element(element) = node else {
                continue;
            };
            if element.tag().as_ref() != FILE_EMBED_NODE {
                continue;
            }
            if let Some(Out::Any(Any::String(file_id))) =
                element.get_attribute(&transaction, "fileId")
            {
                if is_file_id(file_id.as_bytes()) {
                    file_ids.insert(file_id.to_string());
                }
            }
        }
    }
    Ok(DocumentFileUse { title, file_ids })
}

pub fn embedded_file_ids_in_ydoc_update(update_bytes: &[u8]) -> BTreeSet<String> {
    embedded_file_id_offsets(update_bytes)
        .map(|start| {
            String::from_utf8_lossy(&update_bytes[start..start + FILE_ID_HEX_LEN]).into_owned()
        })
        .collect()
}

pub fn remap_embedded_file_ids_in_ydoc_update(
    update_bytes: &[u8],
    file_ids: &BTreeMap<String, String>,
) -> Vec<u8> {
    let mut remapped = update_bytes.to_vec();
    for start in embedded_file_id_offsets(update_bytes) {
        let source = String::from_utf8_lossy(&update_bytes[start..start + FILE_ID_HEX_LEN]);
        if let Some(target) = file_ids
            .get(source.as_ref())
            .filter(|target| is_file_id(target.as_bytes()))
        {
            remapped[start..start + FILE_ID_HEX_LEN].copy_from_slice(target.as_bytes());
        }
    }
    remapped
}

fn embedded_file_id_offsets(update_bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let mut offset = 0;
    std::iter::from_fn(move || {
        while let Some(found) = update_bytes[offset..]
            .windows(SINGLE_STRING_ATTRIBUTE_VALUE_OF_FILE_ID_LEN_V1.len())
            .position(|window| window == SINGLE_STRING_ATTRIBUTE_VALUE_OF_FILE_ID_LEN_V1)
        {
            let start = offset + found + SINGLE_STRING_ATTRIBUTE_VALUE_OF_FILE_ID_LEN_V1.len();
            offset = start;
            if update_bytes
                .get(start..start + FILE_ID_HEX_LEN)
                .is_some_and(is_file_id)
            {
                return Some(start);
            }
        }
        None
    })
}

fn is_file_id(candidate: &[u8]) -> bool {
    candidate.len() == FILE_ID_HEX_LEN
        && candidate
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

fn insert_sync_outbox_file_links_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    links: &[SyncOutboxFileLink],
) -> Result<(), StoreError> {
    for link in links {
        crate::validate_file_id(&link.file_id)?;
        transaction.execute(
            "INSERT OR IGNORE INTO sync_outbox_file_links (outbox_id, file_id, link)
             VALUES (?1, ?2, ?3)",
            params![to_i64(outbox_id, crate::StoreNumericField::SyncDocumentFileReferencesInsertSyncOutboxFileLinksInTransactionWriteOutboxId)?, link.file_id, link.kind.as_str()],
        )?;
    }
    Ok(())
}

pub(crate) fn link_first_file_entry_publication_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    file_id: &str,
) -> Result<(), StoreError> {
    let created: bool = transaction.query_row(
        "SELECT EXISTS (
           SELECT 1 FROM sync_outbox_file_links WHERE file_id = ?1 AND link = 'creates'
         )",
        params![file_id],
        |row| row.get(0),
    )?;
    if created {
        return Ok(());
    }
    insert_sync_outbox_file_links_in_transaction(
        transaction,
        outbox_id,
        &[SyncOutboxFileLink {
            file_id: file_id.to_string(),
            kind: SyncOutboxFileLinkKind::Creates,
        }],
    )
}

pub(crate) fn link_document_items_to_unpublished_file_creates_in_transaction(
    transaction: &Transaction<'_>,
    embedded_file_ids: &BTreeSet<String>,
    outbox_ids: &[u64],
) -> Result<(), StoreError> {
    for file_id in embedded_file_ids {
        let create_unpublished: bool = transaction.query_row(
            &format!("SELECT {}", file_create_not_on_relay("?1")),
            params![file_id],
            |row| row.get(0),
        )?;
        if !create_unpublished {
            continue;
        }
        for outbox_id in outbox_ids {
            insert_sync_outbox_file_links_in_transaction(
                transaction,
                *outbox_id,
                &[SyncOutboxFileLink {
                    file_id: file_id.clone(),
                    kind: SyncOutboxFileLinkKind::NeedsCreatePublished,
                }],
            )?;
        }
    }
    Ok(())
}

fn outbox_row_unsent(alias: &str) -> String {
    format!(
        "{alias}.status IN ('waiting', 'in-flight')
         AND NOT {refused}",
        refused = crate::sync::outbox_row_publish_refused(alias),
    )
}

pub(crate) fn unacknowledged_document_edits_embedding_file_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Vec<(facets_sync::ScopeId, String)>, StoreError> {
    crate::validate_file_id(file_id)?;
    let mut statement = connection.prepare(&format!(
        "SELECT edit.scope_id, edit.logical_document_id, update_row.update_bytes
         FROM sync_outbox AS edit
         JOIN opaque_updates AS update_row
           ON update_row.scope_id = edit.scope_id
          AND update_row.stream_id = edit.logical_document_id
          AND update_row.sequence BETWEEN edit.local_update_sequence
              AND COALESCE(edit.local_update_sequence_through, edit.local_update_sequence)
         WHERE edit.logical_document_id IS NOT NULL
           AND {edit_awaits_delivery}
         ORDER BY edit.id ASC",
        edit_awaits_delivery = crate::sync::sync_outbox_sql::outbox_row_awaits_delivery("edit"),
    ))?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Vec<u8>>(2)?,
        ))
    })?;
    let mut documents = Vec::new();
    for row in rows {
        let (scope_id, document_stream_id, update_bytes) = row?;
        let document = (facets_sync::ScopeId::from(scope_id), document_stream_id);
        if embedded_file_ids_in_ydoc_update(&update_bytes).contains(file_id)
            && !documents.contains(&document)
        {
            documents.push(document);
        }
    }
    Ok(documents)
}

fn file_create_not_on_relay(file_id: &str) -> String {
    format!(
        "((EXISTS (
            SELECT 1 FROM file_upload_jobs AS upload
            WHERE upload.file_id = {file_id}
              AND upload.state IN (
                'pending_quota_reservation', 'failed_retryable', 'uploading', 'finalizing'
              )
          )
          AND NOT EXISTS (
            SELECT 1 FROM sync_outbox_file_links AS create_link
            WHERE create_link.file_id = {file_id} AND create_link.link = 'creates'
          ))
          OR EXISTS (
            SELECT 1 FROM sync_outbox_file_links AS create_link
            JOIN sync_outbox AS create_item ON create_item.id = create_link.outbox_id
            WHERE create_link.file_id = {file_id}
              AND create_link.link = 'creates'
              AND {create_item_unsent}
          ))",
        create_item_unsent = outbox_row_unsent("create_item"),
    )
}

fn outbox_item_file_link_unmet(item: &str) -> String {
    format!(
        "EXISTS (
            SELECT 1 FROM sync_outbox_file_links AS held_link
            WHERE held_link.outbox_id = {item}.id
              AND held_link.link = 'needs-create-published'
              AND {create_not_on_relay}
          )",
        create_not_on_relay = file_create_not_on_relay("held_link.file_id"),
    )
}

pub(crate) fn candidate_held_by_file_links() -> String {
    format!(
        "({candidate_unmet}
          OR EXISTS (
            SELECT 1 FROM sync_outbox AS earlier_document_item
            WHERE candidate.logical_document_id IS NOT NULL
              AND earlier_document_item.logical_document_id = candidate.logical_document_id
              AND earlier_document_item.scope_id = candidate.scope_id
              AND earlier_document_item.id < candidate.id
              AND {earlier_unsent}
              AND {earlier_unmet}
          ))",
        earlier_unsent = outbox_row_unsent("earlier_document_item"),
        candidate_unmet = outbox_item_file_link_unmet("candidate"),
        earlier_unmet = outbox_item_file_link_unmet("earlier_document_item"),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EmbeddedFilesReadiness {
    Ready,
    Unknown,
    BytesMissing,
}

pub(crate) fn embedded_files_readiness_in_transaction(
    transaction: &Transaction<'_>,
    file_ids: &BTreeSet<String>,
) -> Result<EmbeddedFilesReadiness, StoreError> {
    let mut readiness = EmbeddedFilesReadiness::Ready;
    for file_id in file_ids {
        let (known, bytes_local): (bool, bool) = transaction.query_row(
            "SELECT
               EXISTS (SELECT 1 FROM file_manifest_tombstones WHERE file_id = ?1)
                 OR EXISTS (SELECT 1 FROM file_manifest_rows WHERE file_id = ?1),
               NOT EXISTS (
                 SELECT 1 FROM file_manifest_rows AS manifest
                 WHERE manifest.file_id = ?1
                   AND NOT CASE
                     WHEN manifest.preview_ciphertext_sha256 IS NOT NULL THEN EXISTS (
                       SELECT 1 FROM file_encryption_frames AS frame
                       WHERE frame.file_id = manifest.file_id
                         AND frame.revision_id = manifest.revision_id
                         AND frame.rendition = 'preview')
                     ELSE 1
                   END
               )",
            params![file_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let file_readiness = match (known, bytes_local) {
            (false, _) => EmbeddedFilesReadiness::Unknown,
            (true, false) => EmbeddedFilesReadiness::BytesMissing,
            (true, true) => EmbeddedFilesReadiness::Ready,
        };
        readiness = readiness.max(file_readiness);
    }
    Ok(readiness)
}
