use crate::{
    from_i64, to_i64, SignedProviderCleanupRequest, SpaceCleanupState, StoreError,
    StoredSpaceCleanupRequest,
};
use rusqlite::{params, Connection, TransactionBehavior};

pub(crate) fn load_space_cleanup_request_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceCleanupRequest>, StoreError> {
    crate::validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        "SELECT signed_cleanup_request, cleanup_status, cleanup_attempt_count,
        cleanup_next_retry_unix_ms, cleanup_last_outcome FROM space_authority
        WHERE space_id = ?1 AND authority_state = 'closed' AND signed_cleanup_request IS NOT NULL",
    )?;
    let mut rows = statement.query(params![space_id.as_str()])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    Ok(Some(StoredSpaceCleanupRequest {
        space_id: space_id.to_owned(),
        request: SignedProviderCleanupRequest::new(row.get(0)?)?,
        state: SpaceCleanupState::from_sql(&row.get::<_, String>(1)?)?,
        attempt_count: row.get(2)?,
        next_retry_unix_ms: row
            .get::<_, Option<i64>>(3)?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SpacesSpaceCleanupRequestSqlLoadSpaceCleanupRequestFromConnectionReadValue,
                )
            })
            .transpose()?,
        last_outcome: row.get(4)?,
    }))
}

pub(crate) fn prepare_space_cleanup_request_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    request: SignedProviderCleanupRequest,
) -> Result<StoredSpaceCleanupRequest, StoreError> {
    crate::validate_space_id(space_id)?;
    let envelope = request.envelope()?;
    if envelope.operation != facets_crypto::B2CleanupOperation::NamespaceDelete
        || envelope.namespace_path != facets_crypto::b2_space_namespace(&envelope.signer_public_key)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(stored) = load_space_cleanup_request_from_connection(&transaction, space_id)? {
        return Ok(stored);
    }
    let changed = transaction.execute("UPDATE space_authority SET signed_cleanup_request = ?1,
        cleanup_status = 'pending' WHERE space_id = ?2 AND authority_state = 'closed' AND signed_cleanup_request IS NULL",
        params![request.as_bytes(), space_id.as_str()])?;
    if changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let stored = load_space_cleanup_request_from_connection(&transaction, space_id)?.ok_or(
        StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        },
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn update_space_cleanup_request_to_connection(
    connection: &mut Connection,
    expected: &StoredSpaceCleanupRequest,
    state: SpaceCleanupState,
    outcome: crate::ProviderCleanupOutcome,
    next_retry_unix_ms: Option<u64>,
) -> Result<StoredSpaceCleanupRequest, StoreError> {
    if !state.is_pending() && next_retry_unix_ms.is_some() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute("UPDATE space_authority SET cleanup_status = ?1, cleanup_attempt_count = cleanup_attempt_count + 1,
        cleanup_next_retry_unix_ms = ?2, cleanup_last_outcome = ?3
        WHERE space_id = ?4 AND signed_cleanup_request = ?5 AND cleanup_attempt_count = ?6
          AND authority_state = 'closed' AND cleanup_status IN ('pending', 'in-progress')",
        params![state.as_str(), next_retry_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceCleanupRequestSqlUpdateSpaceCleanupRequestToConnectionWriteValue)).transpose()?, outcome.as_str(), expected.space_id.as_str(),
            expected.request.as_bytes(), i64::from(expected.attempt_count)])?;
    if state == SpaceCleanupState::Complete {
        let scope_id: Option<String> = transaction.query_row(
            "SELECT sync_scope_id FROM space_authority WHERE space_id = ?1",
            params![expected.space_id.as_str()],
            |row| row.get(0),
        )?;
        if let Some(scope_id) = scope_id {
            crate::sqlite_stores::owned_space_closure_store::complete_owned_space_cleanup_for_scope_in_connection(
                &transaction,
                &scope_id,
            )?;
        }
    }
    let stored = load_space_cleanup_request_from_connection(&transaction, &expected.space_id)?
        .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn space_cleanups_due_sql(now: &str) -> String {
    format!(
        "SELECT cleanup.space_id AS space_id, {due} AS attention_unix_ms
         FROM space_authority AS cleanup
         WHERE cleanup.signed_cleanup_request IS NOT NULL AND {due} IS NOT NULL",
        due = crate::sync::space_cleanup_due_at("cleanup", now, "0"),
    )
}

pub(crate) fn list_due_space_cleanup_ids_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<facets_sync::SpaceId>, StoreError> {
    let due = space_cleanups_due_sql("?1");
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SpacesSpaceCleanupRequestSqlDueCleanupsWriteNow,
    )?;
    let mut statement = connection.prepare(&format!(
        "SELECT due.space_id FROM ({due}) AS due WHERE due.attention_unix_ms <= ?1"
    ))?;
    let ids = statement
        .query_map(params![now], |row| row.get::<_, String>(0))?
        .map(|id| id.map(facets_sync::SpaceId::from))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

pub(crate) fn next_space_cleanup_due_unix_ms_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Option<u64>, StoreError> {
    let due = space_cleanups_due_sql("?1");
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SpacesSpaceCleanupRequestSqlNextCleanupDueWriteNow,
    )?;
    connection
        .query_row(
            &format!("SELECT MIN(due.attention_unix_ms) FROM ({due}) AS due"),
            params![now],
            |row| row.get::<_, Option<i64>>(0),
        )?
        .map(|attention| {
            from_i64(
                attention,
                crate::StoreNumericField::SpacesSpaceCleanupRequestSqlNextCleanupDueReadAttention,
            )
        })
        .transpose()
}

pub(crate) fn complete_space_cleanup_for_scope_in_connection(
    connection: &rusqlite::Connection,
    scope_id: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE space_authority SET
           cleanup_status = 'complete', cleanup_next_retry_unix_ms = NULL,
           cleanup_last_outcome = 'complete'
         WHERE sync_scope_id = ?1 AND authority_state = 'closed'
           AND signed_cleanup_request IS NOT NULL
           AND cleanup_status IN ('pending', 'in-progress')",
        params![scope_id],
    )?;
    Ok(())
}
