use std::collections::BTreeSet;

use facets_sync::SpaceId;
use rusqlite::{params, Connection, Row, TransactionBehavior};

use crate::{from_i64, to_i64, validate_space_id, StoreError, SYNC_OUTBOX_PUBLISHING_LEASE_MS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinBundleSendState {
    Pending,
    Held,
    InFlight,
    Done,
    Ended,
}

impl JoinBundleSendState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Held => "held",
            Self::InFlight => "in-flight",
            Self::Done => "done",
            Self::Ended => "ended",
        }
    }

    fn parse(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "held" => Ok(Self::Held),
            "in-flight" => Ok(Self::InFlight),
            "done" => Ok(Self::Done),
            "ended" => Ok(Self::Ended),
            _ => Err(StoreError::InvalidSpaceMembershipState),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredJoinBundleSend {
    pub space_id: SpaceId,
    pub target_epoch: u64,
    pub recipient: Option<String>,
    pub state: JoinBundleSendState,
    pub attempt_count: u64,
    pub refused_over_byte_cap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinBundleSendSettlement {
    Done { verified_at_unix_ms: u64 },
    Ended,
    Pending { next_retry_unix_ms: u64 },
    Held,
}

pub const JOIN_BUNDLE_SEND_REVERIFY_SPACING_MS: u64 = 60 * 60 * 1000;

pub(crate) fn join_bundle_send_due_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE {row}.send_state
               WHEN 'pending' THEN COALESCE({row}.next_retry_unix_ms, {now})
               WHEN 'in-flight' THEN {row}.claimed_at_unix_ms + {lease}
               WHEN 'done' THEN {row}.verified_at_unix_ms + {JOIN_BUNDLE_SEND_REVERIFY_SPACING_MS} END)"
    )
}

pub(crate) fn join_bundle_sends_due_sql(now: &str, lease: &str) -> String {
    format!(
        "SELECT send.space_id AS space_id,
                send.target_epoch AS target_epoch,
                {due} AS attention_unix_ms,
                send.send_state = 'held' AS checked_each_pass,
                send.send_state = 'done' AS awaits_obligation_scan
         FROM join_bundle_sends AS send",
        due = join_bundle_send_due_at("send", now, lease),
    )
}

const JOIN_BUNDLE_SEND_SHOWN_SQL: &str = "send.send_state NOT IN ('done', 'ended')
     AND NOT (send.send_state = 'pending'
              AND send.attempt_count = 0
              AND send.next_retry_unix_ms > ?1)
     AND NOT EXISTS (
       SELECT 1 FROM space_authority AS authority
       WHERE authority.space_id = send.space_id
         AND authority.authority_state = 'closed'
     )";

const JOIN_BUNDLE_SEND_COLUMNS_SQL: &str = "send.space_id, send.target_epoch, send.recipient,
     send.send_state, send.attempt_count, send.refused_over_byte_cap";

fn target_epoch_param(target_epoch: u64) -> Result<i64, StoreError> {
    to_i64(
        target_epoch,
        crate::StoreNumericField::SyncJoinBundleSendSqlWriteTargetEpoch,
    )
}

fn unix_ms_param(value: u64) -> Result<i64, StoreError> {
    to_i64(
        value,
        crate::StoreNumericField::SyncJoinBundleSendSqlWriteUnixMs,
    )
}

fn attempt_count_param(attempt_count: u64) -> Result<i64, StoreError> {
    to_i64(
        attempt_count,
        crate::StoreNumericField::SyncJoinBundleSendSqlWriteAttemptCount,
    )
}

fn lease_param() -> Result<i64, StoreError> {
    to_i64(
        SYNC_OUTBOX_PUBLISHING_LEASE_MS,
        crate::StoreNumericField::SyncJoinBundleSendSqlWriteLease,
    )
}

fn stored_join_bundle_send(row: &Row<'_>) -> Result<StoredJoinBundleSend, StoreError> {
    Ok(StoredJoinBundleSend {
        space_id: SpaceId::from(row.get::<_, String>(0)?),
        target_epoch: from_i64(
            row.get::<_, i64>(1)?,
            crate::StoreNumericField::SyncJoinBundleSendSqlReadTargetEpoch,
        )?,
        recipient: row.get::<_, Option<String>>(2)?,
        state: JoinBundleSendState::parse(&row.get::<_, String>(3)?)?,
        attempt_count: from_i64(
            row.get::<_, i64>(4)?,
            crate::StoreNumericField::SyncJoinBundleSendSqlReadAttemptCount,
        )?,
        refused_over_byte_cap: row.get::<_, bool>(5)?,
    })
}

pub(crate) fn request_join_bundle_send_in_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    target_epoch: u64,
    recipient: Option<&str>,
) -> Result<JoinBundleSendState, StoreError> {
    validate_space_id(space_id)?;
    let target_epoch = target_epoch_param(target_epoch)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO join_bundle_sends (
            space_id, target_epoch, recipient, send_state, attempt_count, refused_over_byte_cap
         ) VALUES (?1, ?2, ?3, 'pending', 0, 0)
         ON CONFLICT(space_id, target_epoch) DO UPDATE SET
            recipient = COALESCE(join_bundle_sends.recipient, excluded.recipient)
         WHERE join_bundle_sends.recipient IS NULL AND excluded.recipient IS NOT NULL",
        params![space_id.as_str(), target_epoch, recipient],
    )?;
    let state = transaction.query_row(
        "SELECT send_state FROM join_bundle_sends WHERE space_id = ?1 AND target_epoch = ?2",
        params![space_id.as_str(), target_epoch],
        |row| row.get::<_, String>(0),
    )?;
    transaction.commit()?;
    JoinBundleSendState::parse(&state)
}

pub(crate) fn forget_join_bundle_send_in_connection(
    connection: &Connection,
    space_id: &SpaceId,
    target_epoch: u64,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    Ok(connection.execute(
        "DELETE FROM join_bundle_sends WHERE space_id = ?1 AND target_epoch = ?2",
        params![space_id.as_str(), target_epoch_param(target_epoch)?],
    )? > 0)
}

pub(crate) fn upsert_join_bundle_send_obligation_in_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    target_epoch: u64,
    due_at_unix_ms: u64,
    now_unix_ms: u64,
    reverify_spacing_ms: u64,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    let target_epoch = target_epoch_param(target_epoch)?;
    let due_at = unix_ms_param(due_at_unix_ms.max(1))?;
    let reverify_before = unix_ms_param(now_unix_ms.saturating_sub(reverify_spacing_ms))?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let retired = transaction.execute(
        "DELETE FROM join_bundle_sends
         WHERE space_id = ?1 AND target_epoch < ?2 AND send_state IN ('done', 'ended')",
        params![space_id.as_str(), target_epoch],
    )?;
    let inserted = transaction.execute(
        "INSERT INTO join_bundle_sends (
            space_id, target_epoch, send_state, attempt_count, next_retry_unix_ms,
            refused_over_byte_cap
         ) VALUES (?1, ?2, 'pending', 0, ?3, 0)
         ON CONFLICT(space_id, target_epoch) DO NOTHING",
        params![space_id.as_str(), target_epoch, due_at],
    )?;
    let reopened = transaction.execute(
        "UPDATE join_bundle_sends
         SET send_state = 'pending', attempt_count = 0, next_retry_unix_ms = NULL,
             verified_at_unix_ms = NULL
         WHERE space_id = ?1 AND target_epoch = ?2
           AND send_state = 'done' AND verified_at_unix_ms <= ?3",
        params![space_id.as_str(), target_epoch, reverify_before],
    )?;
    transaction.commit()?;
    Ok(retired + inserted + reopened > 0)
}

fn due_join_bundle_send_keys(
    connection: &Connection,
    now: i64,
    lease: i64,
) -> Result<Vec<(String, i64)>, StoreError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT due.space_id, due.target_epoch FROM ({sends}) AS due
         WHERE (due.attention_unix_ms <= ?1 OR due.checked_each_pass)
           AND NOT due.awaits_obligation_scan
         ORDER BY due.space_id ASC, due.target_epoch ASC",
        sends = join_bundle_sends_due_sql("?1", "?2"),
    ))?;
    let keys = statement
        .query_map(params![now, lease], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(keys)
}

pub(crate) fn list_due_join_bundle_send_space_ids_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<BTreeSet<SpaceId>, StoreError> {
    Ok(
        due_join_bundle_send_keys(connection, unix_ms_param(now_unix_ms)?, lease_param()?)?
            .into_iter()
            .map(|(space_id, _)| SpaceId::from(space_id))
            .collect(),
    )
}

pub(crate) fn join_bundle_reverify_due_in_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM ({sends}) AS due
             WHERE due.awaits_obligation_scan AND due.attention_unix_ms <= ?1)",
            sends = join_bundle_sends_due_sql("?1", "?2"),
        ),
        params![unix_ms_param(now_unix_ms)?, lease_param()?],
        |row| row.get(0),
    )?)
}

pub(crate) fn retire_join_bundle_sends_past_reverify_in_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "DELETE FROM join_bundle_sends
         WHERE (send_state = 'done' AND verified_at_unix_ms + ?2 <= ?1)
            OR EXISTS (
              SELECT 1 FROM space_authority AS authority
              WHERE authority.space_id = join_bundle_sends.space_id
                AND authority.authority_state = 'closed'
            )",
        params![
            unix_ms_param(now_unix_ms)?,
            unix_ms_param(JOIN_BUNDLE_SEND_REVERIFY_SPACING_MS)?
        ],
    )? > 0)
}

pub(crate) fn claim_due_join_bundle_sends_in_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    held_space_ids: &BTreeSet<SpaceId>,
) -> Result<Vec<StoredJoinBundleSend>, StoreError> {
    let now = unix_ms_param(now_unix_ms)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut claimed = Vec::new();
    for (space_id, target_epoch) in due_join_bundle_send_keys(&transaction, now, lease_param()?)? {
        if held_space_ids.contains(&SpaceId::from(space_id.as_str())) {
            continue;
        }
        transaction.execute(
            "UPDATE join_bundle_sends
             SET send_state = 'in-flight', claimed_at_unix_ms = ?3, next_retry_unix_ms = NULL
             WHERE space_id = ?1 AND target_epoch = ?2",
            params![space_id, target_epoch, now],
        )?;
        claimed.push(transaction.query_row(
            &format!(
                "SELECT {JOIN_BUNDLE_SEND_COLUMNS_SQL} FROM join_bundle_sends AS send
                 WHERE send.space_id = ?1 AND send.target_epoch = ?2"
            ),
            params![space_id, target_epoch],
            |row| Ok(stored_join_bundle_send(row)),
        )??);
    }
    transaction.commit()?;
    Ok(claimed)
}

pub(crate) fn settle_join_bundle_send_in_connection(
    connection: &Connection,
    space_id: &SpaceId,
    target_epoch: u64,
    settlement: JoinBundleSendSettlement,
    attempt_count: u64,
    refused_over_byte_cap: bool,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    let (state, next_retry_unix_ms, verified_at_unix_ms) = match settlement {
        JoinBundleSendSettlement::Done {
            verified_at_unix_ms,
        } => (
            JoinBundleSendState::Done,
            None,
            Some(verified_at_unix_ms.max(1)),
        ),
        JoinBundleSendSettlement::Ended => (JoinBundleSendState::Ended, None, None),
        JoinBundleSendSettlement::Pending { next_retry_unix_ms } => (
            JoinBundleSendState::Pending,
            Some(next_retry_unix_ms.max(1)),
            None,
        ),
        JoinBundleSendSettlement::Held => (JoinBundleSendState::Held, None, None),
    };
    connection.execute(
        "UPDATE join_bundle_sends
         SET send_state = ?3, attempt_count = ?4, next_retry_unix_ms = ?5,
             verified_at_unix_ms = ?6, claimed_at_unix_ms = NULL, refused_over_byte_cap = ?7
         WHERE space_id = ?1 AND target_epoch = ?2 AND send_state = 'in-flight'",
        params![
            space_id.as_str(),
            target_epoch_param(target_epoch)?,
            state.as_str(),
            attempt_count_param(attempt_count)?,
            next_retry_unix_ms.map(unix_ms_param).transpose()?,
            verified_at_unix_ms.map(unix_ms_param).transpose()?,
            refused_over_byte_cap,
        ],
    )?;
    Ok(())
}

pub(crate) fn list_shown_join_bundle_sends_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<StoredJoinBundleSend>, StoreError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {JOIN_BUNDLE_SEND_COLUMNS_SQL} FROM join_bundle_sends AS send
         WHERE {JOIN_BUNDLE_SEND_SHOWN_SQL}
         ORDER BY send.space_id ASC, send.target_epoch ASC"
    ))?;
    let mut rows = statement.query(params![unix_ms_param(now_unix_ms)?])?;
    let mut sends = Vec::new();
    while let Some(row) = rows.next()? {
        sends.push(stored_join_bundle_send(row)?);
    }
    Ok(sends)
}
