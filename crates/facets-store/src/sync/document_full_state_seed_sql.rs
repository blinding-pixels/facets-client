use facets_sync::ScopeId;
use rusqlite::{params, OptionalExtension, Transaction};

use crate::{
    from_i64, insert_update_in_transaction, read_head_sequence,
    verified_ydoc_update_is_redundant_against_history, NewOpaqueUpdate, OpaqueUpdateBody,
    StoreError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentFullStateSeedOutcome {
    Seeded,
    AlreadySeeded,
}

pub(crate) fn seed_document_full_state_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_id: &str,
    full_state_update: &[u8],
    seed_origin: &str,
) -> Result<DocumentFullStateSeedOutcome, StoreError> {
    if let Some(existing) = load_seed_by_origin(transaction, scope_id, document_id, seed_origin)? {
        if existing != full_state_update {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        return Ok(DocumentFullStateSeedOutcome::AlreadySeeded);
    }
    if adopt_exact_update_as_seed(
        transaction,
        scope_id,
        document_id,
        full_state_update,
        seed_origin,
    )? {
        return Ok(DocumentFullStateSeedOutcome::AlreadySeeded);
    }
    let durable_history =
        crate::load_updates_through_sequence(transaction, scope_id, document_id, None)?;
    if verified_ydoc_update_is_redundant_against_history(full_state_update, &durable_history)? {
        return Ok(DocumentFullStateSeedOutcome::AlreadySeeded);
    }
    let sequence = read_head_sequence(transaction, scope_id, document_id)?
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncDocumentFullStateSeedSqlSeedDocumentFullStateInTransactionCheckRange, prior_cause: None })?;
    insert_update_in_transaction(
        transaction,
        NewOpaqueUpdate {
            scope_id: scope_id.clone(),
            stream_id: document_id.to_string(),
            expected_after_sequence: None,
            update_bytes: full_state_update.to_vec(),
            origin_id: Some(seed_origin.to_string()),
        },
        sequence,
        OpaqueUpdateBody::ReconstructableYdocHistory,
    )?;
    Ok(DocumentFullStateSeedOutcome::Seeded)
}

fn load_seed_by_origin(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_id: &str,
    origin_id: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    let rows = transaction
        .prepare(
            "SELECT updates.update_bytes
             FROM opaque_updates AS updates
             JOIN opaque_update_provenance AS provenance
               ON provenance.scope_id = updates.scope_id
              AND provenance.stream_id = updates.stream_id
              AND provenance.sequence = updates.sequence
             WHERE updates.scope_id = ?1
               AND updates.stream_id = ?2
               AND provenance.origin_id = ?3
             ORDER BY updates.sequence",
        )?
        .query_map(params![scope_id.as_str(), document_id, origin_id], |row| {
            row.get::<_, Vec<u8>>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    match rows.as_slice() {
        [] => Ok(None),
        [bytes] => Ok(Some(bytes.clone())),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

fn adopt_exact_update_as_seed(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_id: &str,
    update_bytes: &[u8],
    seed_origin: &str,
) -> Result<bool, StoreError> {
    let existing = transaction
        .query_row(
            "SELECT updates.sequence
             FROM opaque_updates AS updates
             WHERE updates.scope_id = ?1
               AND updates.stream_id = ?2
               AND updates.update_bytes = ?3
             ORDER BY updates.sequence
             LIMIT 1",
            params![scope_id.as_str(), document_id, update_bytes],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    let Some(sequence) = existing else {
        return Ok(false);
    };
    crate::record_opaque_update_provenance_in_transaction(
        transaction,
        scope_id,
        document_id,
        from_i64(
            sequence,
            crate::StoreNumericField::SyncDocumentFullStateSeedSqlAdoptExactUpdateAsSeedReadSequence,
        )?,
        seed_origin,
    )?;
    Ok(true)
}
