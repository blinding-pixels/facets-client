use rusqlite::{params, Connection, OptionalExtension};

use crate::validation::required_text_is_invalid;
use crate::{from_i64, to_i64, validate_locator, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayHistoryStopKind {
    Behind,
    Forked,
}

impl RelayHistoryStopKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::Forked => "forked",
        }
    }

    pub fn wait_class(self) -> &'static str {
        match self {
            Self::Behind => "relay-history-behind",
            Self::Forked => "relay-history-forked",
        }
    }

    fn from_stored(value: &str) -> Result<Self, StoreError> {
        match value {
            "behind" => Ok(Self::Behind),
            "forked" => Ok(Self::Forked),
            _ => Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelayHistoryToken {
    pub cursor_row_identity: Option<String>,
    pub stream_stop: Option<RelayHistoryStopKind>,
    pub space_stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayHistoryStop {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub since_unix_ms: u64,
    pub kind: RelayHistoryStopKind,
}

const STREAM_ACCEPTED_CURSOR: &str = "MAX(
         sync_relay_history.accepted_cursor_sequence,
         COALESCE((
           SELECT authority.accepted_cursor_sequence
           FROM sync_stream_authority AS authority
           WHERE authority.scope_id = sync_relay_history.scope_id
             AND authority.stream_id = sync_relay_history.stream_id
         ), 0)
       )";

pub(crate) fn load_relay_history_token_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<RelayHistoryToken, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let stream = connection
        .query_row(
            &format!(
                "SELECT (
                          SELECT staged.row_identity
                          FROM sync_relay_row_identities AS staged
                          WHERE staged.scope_id = sync_relay_history.scope_id
                            AND staged.stream_id = sync_relay_history.stream_id
                            AND staged.relay_sequence = {STREAM_ACCEPTED_CURSOR}
                        ),
                        history_broken_kind
                 FROM sync_relay_history
                 WHERE scope_id = ?1 AND stream_id = ?2"
            ),
            params![scope_id.as_str(), stream_id],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            },
        )
        .optional()?;
    let space_stopped = connection.query_row(
        "SELECT EXISTS (
           SELECT 1 FROM sync_relay_history
           WHERE scope_id = ?1 AND history_broken_kind IS NOT NULL
         )",
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    let Some((cursor_row_identity, stream_stop)) = stream else {
        return Ok(RelayHistoryToken {
            space_stopped,
            ..RelayHistoryToken::default()
        });
    };
    Ok(RelayHistoryToken {
        cursor_row_identity,
        stream_stop: stream_stop
            .as_deref()
            .map(RelayHistoryStopKind::from_stored)
            .transpose()?,
        space_stopped,
    })
}

pub(crate) fn stage_relay_row_identities_to_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    fetched_rows: &[(u64, String)],
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    if fetched_rows.iter().any(|(relay_sequence, identity)| {
        *relay_sequence == 0 || required_text_is_invalid(identity)
    }) {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let transaction = connection.unchecked_transaction()?;
    transaction.execute(
        &format!(
            "DELETE FROM sync_relay_row_identities
             WHERE scope_id = ?1 AND stream_id = ?2
               AND relay_sequence < (
                 SELECT {STREAM_ACCEPTED_CURSOR}
                 FROM sync_relay_history
                 WHERE scope_id = ?1 AND stream_id = ?2
               )"
        ),
        params![scope_id.as_str(), stream_id],
    )?;
    for (relay_sequence, identity) in fetched_rows {
        transaction.execute(
            &format!(
                "INSERT INTO sync_relay_row_identities
                   (scope_id, stream_id, relay_sequence, row_identity)
                 SELECT scope_id, stream_id, ?3, ?4
                 FROM sync_relay_history
                 WHERE scope_id = ?1 AND stream_id = ?2
                   AND ?3 > {STREAM_ACCEPTED_CURSOR}
                 ON CONFLICT (scope_id, stream_id, relay_sequence)
                 DO UPDATE SET row_identity = excluded.row_identity"
            ),
            params![
                scope_id.as_str(),
                stream_id,
                to_i64(
                    *relay_sequence,
                    crate::StoreNumericField::RelayHistoryTokenSqlWriteRowSequence,
                )?,
                identity
            ],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn record_relay_history_stop_to_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    kind: RelayHistoryStopKind,
    stopped_at_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    connection.execute(
        "UPDATE sync_relay_history
         SET history_broken_at_unix_ms = COALESCE(history_broken_at_unix_ms, ?3),
             history_broken_kind = CASE
               WHEN history_broken_kind = 'forked' THEN 'forked'
               ELSE ?4
             END
         WHERE scope_id = ?1 AND stream_id = ?2",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(
                stopped_at_unix_ms,
                crate::StoreNumericField::RelayHistoryTokenSqlWriteStoppedAt,
            )?,
            kind.as_str()
        ],
    )?;
    Ok(())
}

pub(crate) fn clear_relay_history_stop_to_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    kind: RelayHistoryStopKind,
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    connection.execute(
        "UPDATE sync_relay_history
         SET history_broken_at_unix_ms = NULL,
             history_broken_kind = NULL
         WHERE scope_id = ?1 AND stream_id = ?2 AND history_broken_kind = ?3",
        params![scope_id.as_str(), stream_id, kind.as_str()],
    )?;
    Ok(())
}

pub(crate) fn load_relay_history_stops_from_connection(
    connection: &Connection,
) -> Result<Vec<RelayHistoryStop>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT scope_id, stream_id, history_broken_at_unix_ms, history_broken_kind
         FROM sync_relay_history
         WHERE history_broken_kind IS NOT NULL
         ORDER BY scope_id, stream_id",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    rows.map(|row| {
        let (scope_id, stream_id, since_unix_ms, kind) = row?;
        Ok(RelayHistoryStop {
            scope_id: scope_id.into(),
            stream_id,
            since_unix_ms: from_i64(
                since_unix_ms,
                crate::StoreNumericField::RelayHistoryTokenSqlReadStoppedAt,
            )?,
            kind: RelayHistoryStopKind::from_stored(&kind)?,
        })
    })
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayHistoryReanchor {
    Reanchored,
    NotRestoredFromHeldGeneration,
    HoldsPositionsTheRestoreLost,
}

pub(crate) fn reanchor_relay_history_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    restored_from_generation: &str,
    history_generation: &str,
    restored_head_relay_sequence: u64,
) -> Result<RelayHistoryReanchor, StoreError> {
    validate_locator(scope_id, stream_id)?;
    if required_text_is_invalid(restored_from_generation)
        || required_text_is_invalid(history_generation)
        || restored_from_generation == history_generation
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let restored_head = to_i64(
        restored_head_relay_sequence,
        crate::StoreNumericField::RelayHistoryTokenSqlWriteRestoredHead,
    )?;
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let persisted = transaction
        .query_row(
            "SELECT history_generation FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    match persisted.as_deref() {
        Some(persisted) if persisted == restored_from_generation => {}
        Some(_) | None => {
            transaction.commit()?;
            return Ok(RelayHistoryReanchor::NotRestoredFromHeldGeneration);
        }
    }
    let highest_held_position = transaction.query_row(
        "SELECT MAX(
           (SELECT COALESCE(MAX(accepted_cursor_sequence), 0) FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2),
           (SELECT COALESCE(MAX(accepted_cursor_sequence), 0) FROM sync_stream_authority
             WHERE scope_id = ?1 AND stream_id = ?2),
           (SELECT COALESCE(MAX(relay_sequence), 0) FROM sync_relay_row_identities
             WHERE scope_id = ?1 AND stream_id = ?2),
           (SELECT COALESCE(MAX(relay_sequence), 0) FROM sync_native_receive_receipts
             WHERE scope_id = ?1 AND lane_id = ?2),
           (SELECT COALESCE(MAX(relay_sequence), 0) FROM sync_lane_publication_receipts
             WHERE scope_id = ?1 AND lane_id = ?2),
           (SELECT COALESCE(MAX(relay_sequence), 0) FROM sync_document_route_receipts
             WHERE scope_id = ?1 AND lane_id = ?2 AND history_generation = ?3),
           (SELECT COALESCE(MAX(relay_sequence), 0) FROM file_tree_operations
             WHERE space_id = ?1 AND substr(?2, 1, length(?4)) <> ?4)
         )",
        params![
            scope_id.as_str(),
            stream_id,
            restored_from_generation,
            facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX
        ],
        |row| row.get::<_, i64>(0),
    )?;
    let highest_held_position =
        highest_held_position.max(crate::sync::highest_published_relay_sequence_in_connection(
            &transaction,
            scope_id,
            stream_id,
        )?);
    if highest_held_position > restored_head {
        transaction.commit()?;
        return Ok(RelayHistoryReanchor::HoldsPositionsTheRestoreLost);
    }
    transaction.execute(
        "UPDATE sync_relay_history
         SET history_generation = ?3,
             history_broken_at_unix_ms = CASE
               WHEN history_broken_kind = 'behind' THEN NULL
               ELSE history_broken_at_unix_ms
             END,
             history_broken_kind = CASE
               WHEN history_broken_kind = 'behind' THEN NULL
               ELSE history_broken_kind
             END
         WHERE scope_id = ?1 AND stream_id = ?2",
        params![scope_id.as_str(), stream_id, history_generation],
    )?;
    crate::sync::carry_document_lane_generation_in_transaction(
        &transaction,
        scope_id,
        stream_id,
        restored_from_generation,
        history_generation,
    )?;
    transaction.commit()?;
    Ok(RelayHistoryReanchor::Reanchored)
}
