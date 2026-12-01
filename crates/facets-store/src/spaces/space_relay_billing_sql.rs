use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, validate_space_id, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceRelayBillingStatus {
    pub space_id: facets_sync::SpaceId,
    pub freeze_reason: Option<facets_sync::RelayFreezeReason>,
    pub seat_limit: Option<u64>,
    pub observed_at_unix_ms: u64,
}

const SPACE_BILLING_REJECTIONS_SQL: &str =
    "SELECT COALESCE(group_concat(rejection, ','), '') FROM (
       SELECT 'membership:' || job.job_id || ':' || job.attempt_count AS rejection
       FROM space_membership_reconciliation_outbox job
       WHERE job.space_id = ?1
         AND job.status = 'failed-retryable'
         AND job.last_error_class IN ('seat-overage', 'storage-overage')
       UNION ALL
       SELECT 'upload:' || upload.job_id || ':' || upload.retry_count AS rejection
       FROM file_upload_jobs upload
       WHERE upload.scope_id = ?1
         AND upload.state = 'failed_retryable'
         AND upload.last_failure = 'quota-denied'
       ORDER BY rejection
     )";

pub(crate) fn save_space_relay_billing_status_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    freeze_reason: Option<facets_sync::RelayFreezeReason>,
    seat_limit: Option<u64>,
    observed_at_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    if observed_at_unix_ms == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceRelayBillingSqlSaveSpaceRelayBillingStatusToConnectionCheckObservedAtUnixMs, prior_cause: None });
    }
    let transaction = connection.transaction()?;
    let space_exists = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_authority WHERE space_id = ?1)",
        params![space_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    if !space_exists {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let previous = load_space_relay_billing_status_from_connection(&transaction, space_id)?;
    let changed = previous.as_ref().and_then(|status| status.freeze_reason) != freeze_reason
        || previous.and_then(|status| status.seat_limit) != seat_limit;
    let seat_limit = seat_limit
        .map(|seats| to_i64(seats, crate::StoreNumericField::SpacesSpaceRelayBillingSqlSaveSpaceRelayBillingStatusToConnectionWriteSeatLimit))
        .transpose()?;
    let covered_rejections = space_billing_rejections(&transaction, space_id)?;
    transaction.execute(
        "INSERT INTO space_relay_billing_status
           (space_id, freeze_reason, observed_at_unix_ms, refresh_due, covered_rejections,
            seat_limit)
         VALUES (?1, ?2, ?3, 0, ?4, ?5)
         ON CONFLICT(space_id) DO UPDATE SET
           freeze_reason = excluded.freeze_reason,
           seat_limit = excluded.seat_limit,
           observed_at_unix_ms = excluded.observed_at_unix_ms,
           refresh_due = 0,
           covered_rejections = excluded.covered_rejections",
        params![
            space_id.as_str(),
            freeze_reason.map(facets_sync::RelayFreezeReason::as_str),
            to_i64(observed_at_unix_ms, crate::StoreNumericField::SpacesSpaceRelayBillingSqlSaveSpaceRelayBillingStatusToConnectionWriteObservedAtUnixMs)?,
            covered_rejections,
            seat_limit,
        ],
    )?;
    if changed {
        crate::invites::release_seat_waiting_admissions_in_connection(
            &transaction,
            Some(space_id),
            observed_at_unix_ms,
        )?;
        crate::spaces::space_storage_usage_sql::mark_space_storage_usage_due_after_billing_change_in_connection(
            &transaction,
            Some(space_id),
        )?;
    }
    transaction.commit()?;
    Ok(changed)
}

pub(crate) fn mark_space_relay_billing_refresh_due_to_connection(
    connection: &Connection,
    observed_before_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "UPDATE space_relay_billing_status SET refresh_due = 1
         WHERE refresh_due = 0 AND observed_at_unix_ms < ?1",
        params![i64::try_from(observed_before_unix_ms).unwrap_or(i64::MAX)],
    )? > 0)
}

pub(crate) fn space_relay_billing_refresh_due_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    let stored = connection
        .query_row(
            "SELECT refresh_due, covered_rejections
             FROM space_relay_billing_status
             WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    Ok(match stored {
        None => true,
        Some((true, _)) => true,
        Some((false, covered)) => covered != space_billing_rejections(connection, space_id)?,
    })
}

pub(crate) fn space_has_seat_parked_invite_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    Ok(connection.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM invite_authority AS invite
             WHERE invite.space_id = ?1 AND {})",
            crate::invites::invite_relay_package_upload_sql::INVITE_PARKED_FOR_SEAT_SQL
        ),
        params![space_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

fn space_billing_rejections(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<String, StoreError> {
    Ok(connection.query_row(
        SPACE_BILLING_REJECTIONS_SQL,
        params![space_id.as_str()],
        |row| row.get::<_, String>(0),
    )?)
}

pub(crate) fn load_space_relay_billing_status_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceRelayBillingStatus>, StoreError> {
    validate_space_id(space_id)?;
    let row = connection
        .query_row(
            "SELECT freeze_reason, observed_at_unix_ms, seat_limit FROM space_relay_billing_status
             WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            },
        )
        .optional()?;
    row.map(|(freeze_reason, observed_at_unix_ms, seat_limit)| {
        Ok(StoredSpaceRelayBillingStatus {
            space_id: space_id.clone(),
            freeze_reason: freeze_reason
                .as_deref()
                .map(relay_freeze_reason_from_str)
                .transpose()?,
            seat_limit: seat_limit
                .map(|seats| from_i64(seats, crate::StoreNumericField::SpacesSpaceRelayBillingSqlLoadSpaceRelayBillingStatusFromConnectionReadSeatLimit))
                .transpose()?,
            observed_at_unix_ms: from_i64(observed_at_unix_ms, crate::StoreNumericField::SpacesSpaceRelayBillingSqlLoadSpaceRelayBillingStatusFromConnectionReadObservedAtUnixMs)?,
        })
    })
    .transpose()
}

fn relay_freeze_reason_from_str(value: &str) -> Result<facets_sync::RelayFreezeReason, StoreError> {
    [
        facets_sync::RelayFreezeReason::SeatOverage,
        facets_sync::RelayFreezeReason::StorageOverage,
        facets_sync::RelayFreezeReason::SubscriptionLapsed,
        facets_sync::RelayFreezeReason::EntitlementExpired,
        facets_sync::RelayFreezeReason::EntitlementUnavailable,
        facets_sync::RelayFreezeReason::EntitlementPending,
    ]
    .into_iter()
    .find(|reason| reason.as_str() == value)
    .ok_or(StoreError::InvalidSpaceBillingState)
}
