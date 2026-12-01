use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, validate_required, SignedProviderCleanupRequest, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredOwnedSpaceClosure {
    pub scope_id: String,
    pub facets_account_id: String,
    pub signed_closure_notice: Vec<u8>,
    pub signed_cleanup_request: SignedProviderCleanupRequest,
    pub closed: bool,
    pub cleanup_complete: bool,
    pub attempt_count: u32,
    pub next_retry_unix_ms: Option<u64>,
}

const SELECT_COLUMNS: &str = "scope_id, facets_account_id, signed_closure_notice,
     signed_cleanup_request, closure_state, cleanup_state, attempt_count, next_retry_unix_ms";

fn row_to_closure(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(
    String,
    String,
    Vec<u8>,
    Vec<u8>,
    String,
    String,
    i64,
    Option<i64>,
)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    ))
}

fn closure_from_columns(
    columns: (
        String,
        String,
        Vec<u8>,
        Vec<u8>,
        String,
        String,
        i64,
        Option<i64>,
    ),
) -> Result<StoredOwnedSpaceClosure, StoreError> {
    let (scope_id, account, notice, cleanup, closure_state, cleanup_state, attempts, retry) =
        columns;
    Ok(StoredOwnedSpaceClosure {
        scope_id,
        facets_account_id: account,
        signed_closure_notice: notice,
        signed_cleanup_request: SignedProviderCleanupRequest::new(cleanup)?,
        closed: match closure_state.as_str() {
            "requested" => false,
            "closed" => true,
            _ => return Err(StoreError::InvalidLocalAccountState),
        },
        cleanup_complete: match cleanup_state.as_str() {
            "pending" => false,
            "complete" => true,
            _ => return Err(StoreError::InvalidLocalAccountState),
        },
        attempt_count: u32::try_from(attempts).map_err(stored_attempt_count_out_of_range)?,
        next_retry_unix_ms: retry
            .map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresOwnedSpaceClosureStoreClosureFromColumnsReadNextRetryUnixMs))
            .transpose()?,
    })
}

pub(crate) fn record_owned_space_closure_in_connection(
    connection: &Connection,
    scope_id: &str,
    facets_account_id: &str,
    signed_closure_notice: &[u8],
    signed_cleanup_request: SignedProviderCleanupRequest,
) -> Result<StoredOwnedSpaceClosure, StoreError> {
    validate_required(crate::StoreValidationField::ScopeId, scope_id)?;
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    if signed_closure_notice.is_empty() {
        return Err(StoreError::InvalidLocalAccountState);
    }
    connection.execute(
        "INSERT INTO owned_space_closure
         (scope_id, facets_account_id, signed_closure_notice, signed_cleanup_request,
          closure_state, cleanup_state)
         VALUES (?1, ?2, ?3, ?4, 'requested', 'pending')
         ON CONFLICT(scope_id) DO UPDATE SET
           signed_closure_notice = excluded.signed_closure_notice
         WHERE owned_space_closure.closure_state = 'requested'",
        params![
            scope_id,
            facets_account_id,
            signed_closure_notice,
            signed_cleanup_request.as_bytes()
        ],
    )?;
    connection
        .query_row(
            &format!("SELECT {SELECT_COLUMNS} FROM owned_space_closure WHERE scope_id = ?1"),
            params![scope_id],
            row_to_closure,
        )
        .optional()?
        .map(closure_from_columns)
        .transpose()?
        .ok_or(StoreError::InvalidLocalAccountState)
}

pub(crate) fn list_owned_space_closures_in_connection(
    connection: &Connection,
    facets_account_id: &str,
) -> Result<Vec<StoredOwnedSpaceClosure>, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let mut statement = connection.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM owned_space_closure
         WHERE facets_account_id = ?1 ORDER BY scope_id"
    ))?;
    let rows = statement.query_map(params![facets_account_id], row_to_closure)?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(closure_from_columns)
        .collect()
}

pub(crate) fn mark_owned_space_closed_in_connection(
    connection: &Connection,
    scope_id: &str,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::ScopeId, scope_id)?;
    connection.execute(
        "UPDATE owned_space_closure SET closure_state = 'closed' WHERE scope_id = ?1",
        params![scope_id],
    )?;
    Ok(())
}

pub(crate) fn settle_owned_space_cleanup_in_connection(
    connection: &Connection,
    expected: &StoredOwnedSpaceClosure,
    complete: bool,
    outcome: &str,
    next_retry_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::ErrorClass, outcome)?;
    let changed = connection.execute(
        "UPDATE owned_space_closure SET
           cleanup_state = CASE WHEN ?2 THEN 'complete' ELSE 'pending' END,
           attempt_count = CASE WHEN ?2 THEN 0 ELSE attempt_count + 1 END,
           next_retry_unix_ms = ?3, last_outcome = ?4
         WHERE scope_id = ?1 AND closure_state = 'closed' AND cleanup_state = 'pending'
           AND attempt_count = ?5",
        params![
            expected.scope_id,
            complete,
            next_retry_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresOwnedSpaceClosureStoreSettleOwnedSpaceCleanupInConnectionWriteNextRetryUnixMs))
                .transpose()?,
            outcome,
            i64::from(expected.attempt_count)
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if complete {
        crate::spaces::complete_space_cleanup_for_scope_in_connection(
            connection,
            &expected.scope_id,
        )?;
    }
    Ok(())
}

pub(crate) fn end_owned_space_closures_without_deletion_request_in_connection(
    connection: &Connection,
    facets_account_id: &str,
) -> Result<(), StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    connection.execute(
        "DELETE FROM owned_space_closure WHERE facets_account_id = ?1",
        params![facets_account_id],
    )?;
    Ok(())
}

fn stored_attempt_count_out_of_range(_: std::num::TryFromIntError) -> StoreError {
    StoreError::NumericRange {
        field: crate::StoreNumericField::SqliteStoresOwnedSpaceClosureStoreClosureFromColumnsCheckAttemptCount, prior_cause: None }
}

pub(crate) fn complete_owned_space_cleanup_for_scope_in_connection(
    connection: &Connection,
    scope_id: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE owned_space_closure SET cleanup_state = 'complete', next_retry_unix_ms = NULL,
           last_outcome = 'space-cleanup-complete'
         WHERE scope_id = ?1 AND closure_state = 'closed' AND cleanup_state = 'pending'",
        params![scope_id],
    )?;
    Ok(())
}

pub(crate) fn list_due_owned_space_cleanups_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    now_unix_ms: u64,
) -> Result<Vec<StoredOwnedSpaceClosure>, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SqliteStoresOwnedSpaceClosureStoreListDueWriteNow,
    )?;
    let mut statement = connection.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM owned_space_closure AS closure
         WHERE closure.facets_account_id = ?1 AND {due} <= ?2 ORDER BY closure.scope_id",
        due = crate::sync::owned_space_cleanup_due_at("closure", "?2", "0"),
    ))?;
    let rows = statement.query_map(params![facets_account_id, now], row_to_closure)?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(closure_from_columns)
        .collect()
}
