use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, validate_required, StoreError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncStepKind {
    AccountSealedRecord,
    SpaceStep,
    PrunedHistoryProbe,
    InviteDiscovery,
    LaneWait,
    AccountCheck,
    DeviceSignOut,
    WakeSecretRetire,
}

impl SyncStepKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::AccountSealedRecord => "account-sealed-record",
            Self::SpaceStep => "space-step",
            Self::PrunedHistoryProbe => "pruned-history-probe",
            Self::InviteDiscovery => "invite-discovery",
            Self::LaneWait => "lane-wait",
            Self::AccountCheck => "account-check",
            Self::DeviceSignOut => "device-sign-out",
            Self::WakeSecretRetire => "wake-secret-retire",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountCheck {
    MemberReturn,
    InviteInbox,
    RecoveryNotices,
    MemberProfiles,
    CloudBackups,
}

impl AccountCheck {
    pub const ALL: [Self; 4] = [
        Self::MemberReturn,
        Self::InviteInbox,
        Self::RecoveryNotices,
        Self::MemberProfiles,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::MemberReturn => "member-return",
            Self::InviteInbox => "invite-inbox",
            Self::RecoveryNotices => "recovery-notices",
            Self::MemberProfiles => "member-profiles",
            Self::CloudBackups => "cloud-backups",
        }
    }

    pub fn repeats_every_ms(self) -> Option<u64> {
        (self == Self::MemberProfiles).then_some(crate::MEMBER_PROFILE_REFRESH_MS)
    }
}

fn mark_sync_step_owed_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO sync_step_retries
           (step_kind, step_key, attempt_count, next_attempt_unix_ms, owed_mark)
         VALUES (?1, ?2, 0, NULL, 1)
         ON CONFLICT(step_kind, step_key) DO UPDATE SET
           next_attempt_unix_ms = NULL,
           owed_mark = owed_mark + 1",
        params![kind.as_str(), key],
    )?;
    Ok(())
}

pub(crate) fn mark_account_record_owed_in_connection(
    connection: &Connection,
    kind: facets_crypto::AccountSealedRecordKind,
) -> Result<(), StoreError> {
    mark_account_record_check_owed_in_connection(connection, kind)?;
    connection.execute(
        "UPDATE sync_step_retries SET wakes_own_phones = 1 WHERE step_kind = ?1 AND step_key = ?2",
        params![SyncStepKind::AccountSealedRecord.as_str(), kind.slug()],
    )?;
    Ok(())
}

pub(crate) fn mark_account_record_check_owed_in_connection(
    connection: &Connection,
    kind: facets_crypto::AccountSealedRecordKind,
) -> Result<(), StoreError> {
    mark_sync_step_owed_in_connection(connection, SyncStepKind::AccountSealedRecord, kind.slug())
}

pub(crate) fn account_record_wakes_own_phones_in_connection(
    connection: &Connection,
    kind_slug: &str,
) -> Result<bool, StoreError> {
    Ok(connection
        .query_row(
            "SELECT wakes_own_phones FROM sync_step_retries WHERE step_kind = ?1 AND step_key = ?2",
            params![SyncStepKind::AccountSealedRecord.as_str(), kind_slug],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        == Some(1))
}

pub(crate) fn mark_device_sign_out_owed_in_connection(
    connection: &Connection,
    device_id: &str,
) -> Result<(), StoreError> {
    mark_sync_step_owed_in_connection(connection, SyncStepKind::DeviceSignOut, device_id)
}

pub(crate) fn mark_wake_secret_retire_owed_in_connection(
    connection: &Connection,
    wake_address: &str,
) -> Result<(), StoreError> {
    mark_sync_step_owed_in_connection(connection, SyncStepKind::WakeSecretRetire, wake_address)
}

pub(crate) fn mark_account_checks_owed_in_connection(
    connection: &Connection,
    checks: &[AccountCheck],
) -> Result<(), StoreError> {
    checks.iter().try_for_each(|check| {
        mark_sync_step_owed_in_connection(connection, SyncStepKind::AccountCheck, check.key())
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredSyncStepRetry {
    pub attempt_count: u64,
    pub next_attempt_unix_ms: Option<u64>,
    pub owed_mark: u64,
}

pub(crate) fn load_sync_step_retry_from_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
) -> Result<Option<StoredSyncStepRetry>, StoreError> {
    validate_required(crate::StoreValidationField::ScopeId, key)?;
    let Some((attempt_count, next_attempt_unix_ms, owed_mark)) = connection
        .query_row(
            "SELECT attempt_count, next_attempt_unix_ms, owed_mark FROM sync_step_retries
             WHERE step_kind = ?1 AND step_key = ?2",
            params![kind.as_str(), key],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    Ok(Some(StoredSyncStepRetry {
        attempt_count: from_i64(
            attempt_count,
            crate::StoreNumericField::SqliteStoresSyncStepRetryStoreLoadReadAttemptCount,
        )?,
        next_attempt_unix_ms: next_attempt_unix_ms
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SqliteStoresSyncStepRetryStoreLoadReadNextAttempt,
                )
            })
            .transpose()?,
        owed_mark: from_i64(
            owed_mark,
            crate::StoreNumericField::SqliteStoresSyncStepRetryStoreLoadReadOwedMark,
        )?,
    }))
}

pub(crate) fn list_sync_step_retry_keys_from_connection(
    connection: &Connection,
    kind: SyncStepKind,
) -> Result<Vec<String>, StoreError> {
    let mut statement = connection
        .prepare("SELECT step_key FROM sync_step_retries WHERE step_kind = ?1 ORDER BY step_key")?;
    let keys = statement
        .query_map(params![kind.as_str()], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(keys)
}

pub(crate) fn save_sync_step_retry_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
    attempt_count: u64,
    next_attempt_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::ScopeId, key)?;
    connection.execute(
        "INSERT INTO sync_step_retries (step_kind, step_key, attempt_count, next_attempt_unix_ms)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(step_kind, step_key) DO UPDATE SET
            attempt_count = excluded.attempt_count,
            next_attempt_unix_ms = excluded.next_attempt_unix_ms",
        params![
            kind.as_str(),
            key,
            to_i64(
                attempt_count,
                crate::StoreNumericField::SqliteStoresSyncStepRetryStoreSaveWriteAttemptCount,
            )?,
            next_attempt_unix_ms
                .map(|value| {
                    to_i64(
                        value,
                        crate::StoreNumericField::SqliteStoresSyncStepRetryStoreSaveWriteNextAttempt,
                    )
                })
                .transpose()?,
        ],
    )?;
    Ok(())
}

pub(crate) fn clear_sync_step_retry_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM sync_step_retries WHERE step_kind = ?1 AND step_key = ?2",
        params![kind.as_str(), key],
    )?;
    Ok(())
}

pub(crate) fn clear_unmarked_sync_step_retry_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM sync_step_retries WHERE step_kind = ?1 AND step_key = ?2 AND owed_mark = 0",
        params![kind.as_str(), key],
    )?;
    Ok(())
}

pub(crate) fn settle_owed_sync_step_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
    owed_mark: u64,
    repeat_at_unix_ms: Option<u64>,
) -> Result<bool, StoreError> {
    let mark = to_i64(
        owed_mark,
        crate::StoreNumericField::SqliteStoresSyncStepRetryStoreSettleWriteOwedMark,
    )?;
    let settled = match repeat_at_unix_ms {
        None => connection.execute(
            "DELETE FROM sync_step_retries
             WHERE step_kind = ?1 AND step_key = ?2 AND owed_mark = ?3",
            params![kind.as_str(), key, mark],
        )?,
        Some(repeat_at) => connection.execute(
            "UPDATE sync_step_retries SET attempt_count = 0, next_attempt_unix_ms = ?4
             WHERE step_kind = ?1 AND step_key = ?2 AND owed_mark = ?3",
            params![
                kind.as_str(),
                key,
                mark,
                to_i64(
                    repeat_at,
                    crate::StoreNumericField::SqliteStoresSyncStepRetryStoreSettleWriteRepeatAt,
                )?
            ],
        )?,
    };
    Ok(settled == 1)
}

pub(crate) fn sync_step_retry_waiting_from_connection(
    connection: &Connection,
    kind: SyncStepKind,
    key: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SqliteStoresSyncStepRetryStoreWaitingWriteNow,
    )?;
    let waiting = connection.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM sync_step_retries AS retry
              WHERE retry.step_kind = ?1 AND retry.step_key = ?2 AND {due} > ?3)",
            due = crate::sync::sync_step_retry_due_at("retry", "?3", "0"),
        ),
        params![kind.as_str(), key, now],
        |row| row.get::<_, bool>(0),
    )?;
    Ok(waiting)
}

pub(crate) fn next_sync_step_retry_due_from_connection(
    connection: &Connection,
    kind: SyncStepKind,
    now_unix_ms: u64,
) -> Result<Option<u64>, StoreError> {
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SqliteStoresSyncStepRetryStoreNextDueWriteNow,
    )?;
    let due = connection.query_row(
        &format!(
            "SELECT MIN({due}) FROM sync_step_retries AS retry WHERE retry.step_kind = ?1",
            due = crate::sync::sync_step_retry_due_at("retry", "?2", "0"),
        ),
        params![kind.as_str(), now],
        |row| row.get::<_, Option<i64>>(0),
    )?;
    due.map(|value| {
        from_i64(
            value,
            crate::StoreNumericField::SqliteStoresSyncStepRetryStoreNextDueReadValue,
        )
    })
    .transpose()
}

pub(crate) fn clear_due_sync_step_retries_in_connection(
    connection: &Connection,
    kind: SyncStepKind,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SqliteStoresSyncStepRetryStoreClearDueWriteNow,
    )?;
    connection.execute(
        &format!(
            "DELETE FROM sync_step_retries AS retry WHERE retry.step_kind = ?1 AND {due} <= ?2",
            due = crate::sync::sync_step_retry_due_at("retry", "?2", "0"),
        ),
        params![kind.as_str(), now],
    )?;
    Ok(())
}

pub(crate) fn account_record_upload_owed_in_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_step_retries
                       WHERE step_kind = 'account-sealed-record' AND step_key <> 'device-list')",
        [],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn device_sign_out_owed_in_connection(
    connection: &Connection,
    device_id: &str,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_step_retries
                       WHERE step_kind = 'device-sign-out' AND step_key = ?1)",
        params![device_id],
        |row| row.get::<_, bool>(0),
    )?)
}
