use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, StoreError, StoreNumericField};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredAccountRelayBillingStatus {
    pub devices_allowed: u64,
    pub storage_limit_bytes: u64,
    pub observed_at_unix_ms: u64,
}

pub(crate) fn save_account_relay_billing_status_to_connection(
    connection: &mut Connection,
    status: StoredAccountRelayBillingStatus,
    quota_parked_failure: &str,
) -> Result<bool, StoreError> {
    if status.observed_at_unix_ms == 0 || status.devices_allowed == 0 {
        return Err(StoreError::NumericRange {
            field: StoreNumericField::AccountRelayBillingSqlCheckStatus,
            prior_cause: None,
        });
    }
    let transaction = connection.transaction()?;
    let previous = load_account_relay_billing_status_from_connection(&transaction)?;
    transaction.execute(
        "INSERT INTO account_relay_billing_status
           (singleton_id, devices_allowed, storage_limit_bytes, observed_at_unix_ms, refresh_due)
         VALUES (1, ?1, ?2, ?3, 0)
         ON CONFLICT(singleton_id) DO UPDATE SET
           devices_allowed = excluded.devices_allowed,
           storage_limit_bytes = excluded.storage_limit_bytes,
           observed_at_unix_ms = excluded.observed_at_unix_ms,
           refresh_due = 0",
        params![
            to_i64(
                status.devices_allowed,
                StoreNumericField::AccountRelayBillingSqlWriteDevicesAllowed
            )?,
            to_i64(
                status.storage_limit_bytes,
                StoreNumericField::AccountRelayBillingSqlWriteStorageLimitBytes
            )?,
            to_i64(
                status.observed_at_unix_ms,
                StoreNumericField::AccountRelayBillingSqlWriteObservedAtUnixMs
            )?,
        ],
    )?;
    let storage_changed =
        previous.map(|previous| previous.storage_limit_bytes) != Some(status.storage_limit_bytes);
    if storage_changed {
        crate::release_file_upload_jobs_parked_for_failure_to_connection(
            &transaction,
            quota_parked_failure,
        )?;
        crate::spaces::space_storage_usage_sql::mark_space_storage_usage_due_after_billing_change_in_connection(
            &transaction,
            None,
        )?;
    }
    transaction.commit()?;
    Ok(storage_changed
        || previous.map(|previous| previous.devices_allowed) != Some(status.devices_allowed))
}

pub(crate) fn mark_account_relay_billing_refresh_due_to_connection(
    connection: &Connection,
    observed_before_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "UPDATE account_relay_billing_status SET refresh_due = 1
         WHERE refresh_due = 0 AND observed_at_unix_ms < ?1",
        params![i64::try_from(observed_before_unix_ms).unwrap_or(i64::MAX)],
    )? > 0)
}

pub(crate) fn account_relay_billing_refresh_due_from_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(connection
        .query_row(
            "SELECT refresh_due FROM account_relay_billing_status WHERE singleton_id = 1",
            [],
            |row| row.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(true))
}

pub(crate) fn load_account_relay_billing_status_from_connection(
    connection: &Connection,
) -> Result<Option<StoredAccountRelayBillingStatus>, StoreError> {
    let row = connection
        .query_row(
            "SELECT devices_allowed, storage_limit_bytes, observed_at_unix_ms
             FROM account_relay_billing_status WHERE singleton_id = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |(devices_allowed, storage_limit_bytes, observed_at_unix_ms)| {
            Ok(StoredAccountRelayBillingStatus {
                devices_allowed: from_i64(
                    devices_allowed,
                    StoreNumericField::AccountRelayBillingSqlReadDevicesAllowed,
                )?,
                storage_limit_bytes: from_i64(
                    storage_limit_bytes,
                    StoreNumericField::AccountRelayBillingSqlReadStorageLimitBytes,
                )?,
                observed_at_unix_ms: from_i64(
                    observed_at_unix_ms,
                    StoreNumericField::AccountRelayBillingSqlReadObservedAtUnixMs,
                )?,
            })
        },
    )
    .transpose()
}
