use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{to_i64, validate_required, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRetirementReason {
    AccountDeleted,
    SignedOutOfAccount,
}

impl DeviceRetirementReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccountDeleted => "account-deleted",
            Self::SignedOutOfAccount => "signed-out-of-account",
        }
    }

    fn from_sql(value: &str) -> Result<Self, StoreError> {
        match value {
            "account-deleted" => Ok(Self::AccountDeleted),
            "signed-out-of-account" => Ok(Self::SignedOutOfAccount),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }
}

pub(crate) const DEVICE_RETIRED_SQL: &str = "EXISTS (SELECT 1 FROM device_retirement)";

pub(crate) fn load_device_retirement_from_connection(
    connection: &Connection,
) -> Result<Option<DeviceRetirementReason>, StoreError> {
    connection
        .query_row(
            "SELECT retirement_reason FROM device_retirement WHERE singleton_id = 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(|reason| DeviceRetirementReason::from_sql(&reason))
        .transpose()
}

pub(crate) fn record_device_retirement_in_connection(
    connection: &mut Connection,
    facets_account_id: &str,
    reason: DeviceRetirementReason,
    retired_at_unix_ms: u64,
    never_sent_rows: Option<facets_sync::RowSettlement>,
) -> Result<DeviceRetirementReason, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = insert_device_retirement_in_transaction(
        &transaction,
        facets_account_id,
        reason,
        retired_at_unix_ms,
        never_sent_rows,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn insert_device_retirement_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    facets_account_id: &str,
    reason: DeviceRetirementReason,
    retired_at_unix_ms: u64,
    never_sent_rows: Option<facets_sync::RowSettlement>,
) -> Result<DeviceRetirementReason, StoreError> {
    transaction.execute(
        "INSERT INTO device_retirement
         (singleton_id, facets_account_id, retirement_reason, retired_at_unix_ms)
         VALUES (1, ?1, ?2, ?3)
         ON CONFLICT(singleton_id) DO NOTHING",
        params![
            facets_account_id,
            reason.as_str(),
            to_i64(retired_at_unix_ms, crate::StoreNumericField::SqliteStoresDeviceRetirementStoreRecordDeviceRetirementInConnectionWriteRetiredAtUnixMs)?
        ],
    )?;
    crate::sync::end_never_sent_sync_outbox_rows_in_transaction(transaction, never_sent_rows)?;
    load_device_retirement_from_connection(transaction)?.ok_or(StoreError::InvalidLocalAccountState)
}

pub(crate) const DEVICE_HANDED_OVER_SQL: &str = "EXISTS (SELECT 1 FROM device_handover)";

pub(crate) fn device_handed_over_in_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(
        connection.query_row(&format!("SELECT {DEVICE_HANDED_OVER_SQL}"), [], |row| {
            row.get::<_, bool>(0)
        })?,
    )
}

pub(crate) fn complete_device_handover_in_connection(
    connection: &mut Connection,
    facets_account_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if device_handed_over_in_connection(&transaction)? {
        return Ok(true);
    }
    let unsent = crate::sync::any_sync_outbox_awaits_delivery_in_connection(&transaction)?
        || crate::files::manifest_sql::any_unfinished_file_upload_in_connection(&transaction)?
        || crate::spaces::any_outstanding_membership_reconciliation_in_connection(&transaction)?
        || super::sync_step_retry_store::account_record_upload_owed_in_connection(&transaction)?;
    if unsent {
        return Ok(false);
    }
    transaction.execute(
        "INSERT INTO device_handover (singleton_id, facets_account_id, handed_over_at_unix_ms)
         VALUES (1, ?1, ?2)",
        params![
            facets_account_id,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SqliteStoresDeviceRetirementStoreCompleteDeviceHandoverWriteNow
            )?
        ],
    )?;
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn device_retirement_in_effect_in_connection(
    connection: &Connection,
) -> Result<Option<DeviceRetirementReason>, StoreError> {
    if let Some(reason) = load_device_retirement_from_connection(connection)? {
        return Ok(Some(reason));
    }
    Ok(device_handed_over_in_connection(connection)?
        .then_some(DeviceRetirementReason::SignedOutOfAccount))
}

pub(crate) fn reject_edit_on_retired_device_in_connection(
    connection: &Connection,
) -> Result<(), StoreError> {
    match device_retirement_in_effect_in_connection(connection)? {
        Some(reason) => Err(StoreError::DeviceRetired(reason)),
        None => Ok(()),
    }
}
