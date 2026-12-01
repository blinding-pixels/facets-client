use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{from_i64, to_i64, validate_required, SignedProviderCleanupRequest, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountDeletionState {
    Requested,
    DeletionStarted,
    BackupsDeleted,
    RelayDeleted,
    LocalUnlinked,
}

impl AccountDeletionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::DeletionStarted => "deletion-started",
            Self::BackupsDeleted => "backups-deleted",
            Self::RelayDeleted => "relay-deleted",
            Self::LocalUnlinked => "local-unlinked",
        }
    }

    fn from_sql(value: &str) -> Result<Self, StoreError> {
        match value {
            "requested" => Ok(Self::Requested),
            "deletion-started" => Ok(Self::DeletionStarted),
            "backups-deleted" => Ok(Self::BackupsDeleted),
            "relay-deleted" => Ok(Self::RelayDeleted),
            "local-unlinked" => Ok(Self::LocalUnlinked),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }

    fn order(self) -> u8 {
        match self {
            Self::Requested => 0,
            Self::DeletionStarted => 1,
            Self::BackupsDeleted => 2,
            Self::RelayDeleted => 3,
            Self::LocalUnlinked => 4,
        }
    }

    pub fn relay_account_deleted(self) -> bool {
        matches!(self, Self::RelayDeleted | Self::LocalUnlinked)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAccountDeletionRequest {
    pub facets_account_id: String,
    pub client_mutation_id: String,
    pub state: AccountDeletionState,
    pub signed_backup_cleanup_request: SignedProviderCleanupRequest,
    pub attempt_count: u32,
    pub next_retry_unix_ms: Option<u64>,
    pub last_outcome: Option<String>,
    pub requested_at_unix_ms: u64,
    pub backup_cleanup_owed: bool,
    pub backup_final_sweep_after_unix_ms: Option<u64>,
}

pub(crate) const ACCOUNT_BACKUP_FINAL_SWEEP_DELAY_MS: u64 = 24 * 60 * 60 * 1000;

pub(crate) fn load_account_deletion_request_from_connection(
    connection: &Connection,
    facets_account_id: &str,
) -> Result<Option<StoredAccountDeletionRequest>, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let row = connection
        .query_row(
            "SELECT client_mutation_id, deletion_state, signed_backup_cleanup_request,
             attempt_count, next_retry_unix_ms, last_outcome, requested_at_unix_ms,
             backup_cleanup_owed, backup_final_sweep_after_unix_ms
             FROM account_deletion_request WHERE facets_account_id = ?1",
            params![facets_account_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, bool>(7)?,
                    row.get::<_, Option<i64>>(8)?,
                ))
            },
        )
        .optional()?;
    let Some((
        cmid,
        state,
        request,
        attempts,
        retry,
        outcome,
        requested_at,
        backup_cleanup_owed,
        final_sweep_after,
    )) = row
    else {
        return Ok(None);
    };
    Ok(Some(StoredAccountDeletionRequest {
        facets_account_id: facets_account_id.to_owned(),
        client_mutation_id: cmid,
        state: AccountDeletionState::from_sql(&state)?,
        signed_backup_cleanup_request: SignedProviderCleanupRequest::new(request)?,
        attempt_count: u32::try_from(attempts).map_err(stored_attempt_count_out_of_range)?,
        next_retry_unix_ms: retry
            .map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreLoadAccountDeletionRequestFromConnectionReadNextRetryUnixMs))
            .transpose()?,
        last_outcome: outcome,
        requested_at_unix_ms: from_i64(requested_at, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreLoadAccountDeletionRequestFromConnectionReadRequestedAtUnixMs)?,
        backup_cleanup_owed,
        backup_final_sweep_after_unix_ms: final_sweep_after
            .map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreLoadAccountDeletionRequestFromConnectionReadBackupFinalSweepAfterUnixMs))
            .transpose()?,
    }))
}

pub(crate) fn request_account_deletion_in_connection(
    connection: &mut Connection,
    facets_account_id: &str,
    client_mutation_id: &facets_crypto::ClientMutationId,
    signed_backup_cleanup_request: SignedProviderCleanupRequest,
    requested_at_unix_ms: u64,
) -> Result<StoredAccountDeletionRequest, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let envelope = signed_backup_cleanup_request.envelope()?;
    if envelope.operation != facets_crypto::B2CleanupOperation::NamespaceDelete
        || envelope.namespace_path
            != facets_crypto::b2_backup_namespace(&envelope.signer_public_key)
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO account_deletion_request
         (facets_account_id, client_mutation_id, deletion_state, signed_backup_cleanup_request,
          requested_at_unix_ms)
         VALUES (?1, ?2, 'requested', ?3, ?4)
         ON CONFLICT(facets_account_id) DO NOTHING",
        params![
            facets_account_id,
            client_mutation_id.as_str(),
            signed_backup_cleanup_request.as_bytes(),
            to_i64(requested_at_unix_ms, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreRequestAccountDeletionInConnectionWriteRequestedAtUnixMs)?
        ],
    )?;
    let stored = load_account_deletion_request_from_connection(&transaction, facets_account_id)?
        .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn settle_account_deletion_step_in_connection(
    connection: &mut Connection,
    expected: &StoredAccountDeletionRequest,
    next_state: AccountDeletionState,
    outcome: &str,
    next_retry_unix_ms: Option<u64>,
) -> Result<StoredAccountDeletionRequest, StoreError> {
    validate_required(crate::StoreValidationField::ErrorClass, outcome)?;
    let advance = next_state.order() > expected.state.order();
    if next_state.order() < expected.state.order() || (advance && next_retry_unix_ms.is_some()) {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        "UPDATE account_deletion_request SET deletion_state = ?1,
         attempt_count = CASE WHEN ?2 THEN 0 ELSE attempt_count + 1 END,
         next_retry_unix_ms = ?3, last_outcome = ?4
         WHERE facets_account_id = ?5 AND client_mutation_id = ?6
           AND deletion_state = ?7 AND attempt_count = ?8",
        params![
            next_state.as_str(),
            advance,
            next_retry_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreSettleAccountDeletionStepInConnectionWriteNextRetryUnixMs))
                .transpose()?,
            outcome,
            expected.facets_account_id,
            expected.client_mutation_id,
            expected.state.as_str(),
            i64::from(expected.attempt_count)
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let stored =
        load_account_deletion_request_from_connection(&transaction, &expected.facets_account_id)?
            .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn record_account_deleted_owing_backup_cleanup_in_connection(
    connection: &mut Connection,
    expected: &StoredAccountDeletionRequest,
    outcome: &str,
    retired_at_unix_ms: u64,
    never_sent_rows: Option<facets_sync::RowSettlement>,
) -> Result<StoredAccountDeletionRequest, StoreError> {
    validate_required(crate::StoreValidationField::ErrorClass, outcome)?;
    if expected.state.order() >= AccountDeletionState::BackupsDeleted.order() {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    super::device_retirement_store::insert_device_retirement_in_transaction(
        &transaction,
        &expected.facets_account_id,
        crate::DeviceRetirementReason::AccountDeleted,
        retired_at_unix_ms,
        never_sent_rows,
    )?;
    let changed = transaction.execute(
        "UPDATE account_deletion_request SET deletion_state = 'local-unlinked',
         backup_cleanup_owed = 1, attempt_count = 0, next_retry_unix_ms = NULL,
         last_outcome = ?1, backup_final_sweep_after_unix_ms = ?6
         WHERE facets_account_id = ?2 AND client_mutation_id = ?3
           AND deletion_state = ?4 AND attempt_count = ?5",
        params![
            outcome,
            expected.facets_account_id,
            expected.client_mutation_id,
            expected.state.as_str(),
            i64::from(expected.attempt_count),
            to_i64(
                retired_at_unix_ms.saturating_add(ACCOUNT_BACKUP_FINAL_SWEEP_DELAY_MS),
                crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreRecordAccountDeletedOwingBackupCleanupInConnectionWriteBackupFinalSweepAfterUnixMs,
            )?
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let stored =
        load_account_deletion_request_from_connection(&transaction, &expected.facets_account_id)?
            .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn settle_owed_account_backup_cleanup_in_connection(
    connection: &mut Connection,
    expected: &StoredAccountDeletionRequest,
    complete: bool,
    outcome: &str,
    next_retry_unix_ms: Option<u64>,
    now_unix_ms: u64,
) -> Result<StoredAccountDeletionRequest, StoreError> {
    validate_required(crate::StoreValidationField::ErrorClass, outcome)?;
    if !expected.backup_cleanup_owed || complete == next_retry_unix_ms.is_some() {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let final_sweep_after = expected
        .backup_final_sweep_after_unix_ms
        .ok_or(StoreError::InvalidLocalAccountState)?;
    let (still_owed, next_retry_unix_ms) = match (complete, now_unix_ms >= final_sweep_after) {
        (true, true) => (false, None),
        (true, false) => (true, Some(final_sweep_after)),
        (false, _) => (true, next_retry_unix_ms),
    };
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        "UPDATE account_deletion_request SET backup_cleanup_owed = ?1,
         attempt_count = CASE WHEN ?7 THEN 0 ELSE attempt_count + 1 END,
         next_retry_unix_ms = ?2, last_outcome = ?3
         WHERE facets_account_id = ?4 AND client_mutation_id = ?5
           AND backup_cleanup_owed = 1 AND attempt_count = ?6",
        params![
            still_owed,
            next_retry_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreSettleOwedAccountBackupCleanupInConnectionWriteNextRetryUnixMs))
                .transpose()?,
            outcome,
            expected.facets_account_id,
            expected.client_mutation_id,
            i64::from(expected.attempt_count),
            complete
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let stored =
        load_account_deletion_request_from_connection(&transaction, &expected.facets_account_id)?
            .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn settle_local_unlinked_owing_final_backup_sweep_in_connection(
    connection: &mut Connection,
    expected: &StoredAccountDeletionRequest,
    outcome: &str,
    now_unix_ms: u64,
) -> Result<StoredAccountDeletionRequest, StoreError> {
    validate_required(crate::StoreValidationField::ErrorClass, outcome)?;
    if !expected.state.relay_account_deleted() || expected.backup_cleanup_owed {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let final_sweep_after = now_unix_ms.saturating_add(ACCOUNT_BACKUP_FINAL_SWEEP_DELAY_MS);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        "UPDATE account_deletion_request SET deletion_state = 'local-unlinked',
         backup_cleanup_owed = 1, attempt_count = 0, next_retry_unix_ms = ?1,
         backup_final_sweep_after_unix_ms = ?1, last_outcome = ?2
         WHERE facets_account_id = ?3 AND client_mutation_id = ?4
           AND deletion_state = ?5 AND attempt_count = ?6 AND backup_cleanup_owed = 0",
        params![
            to_i64(
                final_sweep_after,
                crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreSettleLocalUnlinkedOwingFinalBackupSweepInConnectionWriteBackupFinalSweepAfterUnixMs,
            )?,
            outcome,
            expected.facets_account_id,
            expected.client_mutation_id,
            expected.state.as_str(),
            i64::from(expected.attempt_count)
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let stored =
        load_account_deletion_request_from_connection(&transaction, &expected.facets_account_id)?
            .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn clear_relay_deleted_account_deletion_request_in_connection(
    connection: &Connection,
    facets_account_id: &str,
) -> Result<(), StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let transaction = connection.unchecked_transaction()?;
    let cleared = transaction.execute(
        "DELETE FROM account_deletion_request
         WHERE facets_account_id = ?1 AND deletion_state IN ('relay-deleted', 'local-unlinked')",
        params![facets_account_id],
    )?;
    if cleared == 1 {
        super::owned_space_closure_store::end_owned_space_closures_without_deletion_request_in_connection(
            &transaction,
            facets_account_id,
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn stored_attempt_count_out_of_range(_: std::num::TryFromIntError) -> StoreError {
    StoreError::NumericRange {
        field: crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreLoadAccountDeletionRequestFromConnectionCheckAttemptCount, prior_cause: None }
}

fn account_deletion_rule_due_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    due: String,
    now: i64,
) -> Result<bool, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    Ok(connection.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM account_deletion_request AS deletion
              WHERE deletion.facets_account_id = ?1 AND {due} <= ?2)"
        ),
        params![facets_account_id, now],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn account_deletion_relay_step_due_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    account_deletion_rule_due_in_connection(
        connection,
        facets_account_id,
        crate::sync::account_deletion_relay_step_due_at("deletion", "?2", "0"),
        to_i64(
            now_unix_ms,
            crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreRelayStepDueWriteNow,
        )?,
    )
}

pub(crate) fn account_backup_cleanup_due_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    account_deletion_rule_due_in_connection(
        connection,
        facets_account_id,
        crate::sync::account_backup_cleanup_due_at("deletion", "?2", "0"),
        to_i64(
            now_unix_ms,
            crate::StoreNumericField::SqliteStoresAccountDeletionRequestStoreBackupCleanupDueWriteNow,
        )?,
    )
}
