use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, validate_required, StoreError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountRecoveryRelayWorkKind {
    WrapUpload,
    NoticeConfirm,
}

impl AccountRecoveryRelayWorkKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::WrapUpload => "wrap-upload",
            Self::NoticeConfirm => "notice-confirm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountRecoveryRelayWorkState {
    Owed,
    Delivered,
    Refused,
}

impl AccountRecoveryRelayWorkState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Owed => "owed",
            Self::Delivered => "delivered",
            Self::Refused => "refused",
        }
    }

    fn parse(value: &str) -> Result<Self, StoreError> {
        match value {
            "owed" => Ok(Self::Owed),
            "delivered" => Ok(Self::Delivered),
            "refused" => Ok(Self::Refused),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredAccountRecoveryRelayWork {
    pub request_id: String,
    pub state: AccountRecoveryRelayWorkState,
    pub attempt_count: u64,
    pub next_retry_unix_ms: Option<u64>,
}

impl StoredAccountRecoveryRelayWork {
    pub fn settled_for(&self, request_id: &str, due: bool) -> bool {
        self.request_id == request_id && !due
    }

    pub fn attempts_for(&self, request_id: &str) -> u64 {
        if self.request_id == request_id {
            self.attempt_count
        } else {
            0
        }
    }
}

pub(crate) fn load_account_recovery_relay_work_from_connection(
    connection: &Connection,
    facets_account_id: &str,
    kind: AccountRecoveryRelayWorkKind,
) -> Result<Option<StoredAccountRecoveryRelayWork>, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let Some((request_id, state, attempt_count, next_retry_unix_ms)) = connection
        .query_row(
            "SELECT request_id, work_state, attempt_count, next_retry_unix_ms
             FROM account_recovery_relay_work
             WHERE facets_account_id = ?1 AND work_kind = ?2",
            params![facets_account_id, kind.as_str()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    Ok(Some(StoredAccountRecoveryRelayWork {
        request_id,
        state: AccountRecoveryRelayWorkState::parse(&state)?,
        attempt_count: from_i64(
            attempt_count,
            crate::StoreNumericField::SqliteStoresAccountRecoveryRelayWorkStoreLoadReadAttemptCount,
        )?,
        next_retry_unix_ms: next_retry_unix_ms
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SqliteStoresAccountRecoveryRelayWorkStoreLoadReadNextRetry,
                )
            })
            .transpose()?,
    }))
}

pub(crate) fn settle_account_recovery_relay_work_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    kind: AccountRecoveryRelayWorkKind,
    request_id: &str,
    state: AccountRecoveryRelayWorkState,
    attempt_count: u64,
    next_retry_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    crate::validation::validate_required_client_mutation_id(request_id)?;
    let next_retry_unix_ms = match state {
        AccountRecoveryRelayWorkState::Owed => next_retry_unix_ms,
        AccountRecoveryRelayWorkState::Delivered | AccountRecoveryRelayWorkState::Refused => None,
    };
    connection.execute(
        "INSERT INTO account_recovery_relay_work (
            facets_account_id, work_kind, request_id, work_state, attempt_count, next_retry_unix_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(facets_account_id, work_kind) DO UPDATE SET
            request_id = excluded.request_id,
            work_state = excluded.work_state,
            attempt_count = excluded.attempt_count,
            next_retry_unix_ms = excluded.next_retry_unix_ms",
        params![
            facets_account_id,
            kind.as_str(),
            request_id,
            state.as_str(),
            to_i64(
                attempt_count,
                crate::StoreNumericField::SqliteStoresAccountRecoveryRelayWorkStoreSettleWriteAttemptCount,
            )?,
            next_retry_unix_ms
                .map(|value| {
                    to_i64(
                        value,
                        crate::StoreNumericField::SqliteStoresAccountRecoveryRelayWorkStoreSettleWriteNextRetry,
                    )
                })
                .transpose()?,
        ],
    )?;
    Ok(())
}

pub(crate) fn reopen_refused_account_recovery_relay_work_in_connection(
    connection: &Connection,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE account_recovery_relay_work
         SET work_state = 'owed', attempt_count = 0, next_retry_unix_ms = NULL
         WHERE work_state = 'refused'",
        [],
    )?;
    Ok(())
}

pub(crate) fn account_recovery_relay_work_due_in_connection(
    connection: &Connection,
    facets_account_id: &str,
    kind: AccountRecoveryRelayWorkKind,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_required(
        crate::StoreValidationField::AccountSubject,
        facets_account_id,
    )?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SqliteStoresAccountRecoveryRelayWorkStoreDueWriteNow,
    )?;
    Ok(connection.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM account_recovery_relay_work AS recovery_work
              WHERE recovery_work.facets_account_id = ?1 AND recovery_work.work_kind = ?2
                AND {due} <= ?3)",
            due = crate::sync::account_recovery_relay_work_due_at("recovery_work", "?3", "0"),
        ),
        params![facets_account_id, kind.as_str(), now],
        |row| row.get::<_, bool>(0),
    )?)
}
