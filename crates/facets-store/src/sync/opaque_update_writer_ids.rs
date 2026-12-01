use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use yrs::{updates::decoder::Decode, ClientID, Update};

use crate::{from_i64, to_i64, validate_locator, ComposedYdocState, StoreError};

pub(crate) const YJS_CLIENT_ID_LIMIT: u64 = 1 << 53;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

const FNV_PRIME: u64 = 0x100_0000_01b3;

pub(crate) fn collect_ydoc_client_ids(update: &Update, client_ids: &mut BTreeSet<ClientID>) {
    client_ids.extend(
        update
            .state_vector_lower()
            .iter()
            .chain(update.state_vector().iter())
            .map(|(client_id, _)| *client_id),
    );
}

fn random_ydoc_writer_client_id(present_clients: &BTreeSet<ClientID>) -> ClientID {
    loop {
        let client_id = ClientID::random();
        if !present_clients.contains(&client_id) {
            return client_id;
        }
    }
}

pub(crate) fn derived_ydoc_writer_client_id<'a>(
    seed: impl IntoIterator<Item = &'a [u8]>,
    present_clients: &BTreeSet<ClientID>,
) -> ClientID {
    let mut hash = seed
        .into_iter()
        .flatten()
        .fold(FNV_OFFSET_BASIS, |hash, byte| fnv1a_step(hash, *byte));
    loop {
        let client_id = ClientID::new((hash ^ (hash >> 53)) & (YJS_CLIENT_ID_LIMIT - 1));
        if !present_clients.contains(&client_id) {
            return client_id;
        }
        hash = fnv1a_step(hash, 0);
    }
}

fn fnv1a_step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

pub(crate) fn load_composed_ydoc_state_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    held_version: Option<&str>,
) -> Result<ComposedYdocState, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(held) = held_version {
        if let Some(unchanged) =
            unchanged_ydoc_head_in_transaction(&transaction, scope_id, stream_id, held)?
        {
            transaction.commit()?;
            return Ok(unchanged);
        }
    }
    let rows = crate::load_updates_through_sequence(&transaction, scope_id, stream_id, None)?;
    let state = if rows.is_empty() {
        None
    } else {
        Some(crate::verified_ydoc_full_state(&rows)?)
    };
    let composed = match &state {
        Some(state) => Update::decode_v1(state).map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ComposedYdocRead(
                crate::StoreYdocReadFailure::from_read_error(&error),
            ),
        })?,
        None => Update::new(),
    };
    let writer_client_id =
        continuous_writer_client_id_in_transaction(&transaction, scope_id, stream_id, &composed)?;
    let latest = rows.last();
    let composed_state = ComposedYdocState {
        state,
        latest_sequence: latest.map(|row| row.sequence),
        latest_stored_at_unix_ms: latest.map(|row| row.stored_at_unix_ms),
        writer_client_id,
    };
    transaction.commit()?;
    Ok(composed_state)
}

fn unchanged_ydoc_head_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    held_version: &str,
) -> Result<Option<ComposedYdocState>, StoreError> {
    let head = transaction
        .query_row(
            "SELECT updates.sequence, updates.stored_at_unix_ms, writers.client_id
             FROM opaque_updates updates
             JOIN opaque_update_writer_ids writers
               ON writers.scope_id = updates.scope_id
              AND writers.stream_id = updates.stream_id
              AND writers.is_current = 1
             WHERE updates.scope_id = ?1 AND updates.stream_id = ?2
               AND updates.ydoc_composition_quarantine_reason IS NULL
             ORDER BY updates.sequence DESC
             LIMIT 1",
            params![scope_id.as_str(), stream_id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((sequence, stored_at, client_id)) = head else {
        return Ok(None);
    };
    let sequence = from_i64(
        sequence,
        crate::StoreNumericField::SyncOpaqueUpdateWriterIdsUnchangedYdocHeadReadSequence,
    )?;
    if sequence.to_string() != held_version {
        return Ok(None);
    }
    Ok(Some(ComposedYdocState {
        state: None,
        latest_sequence: Some(sequence),
        latest_stored_at_unix_ms: Some(from_i64(
            stored_at,
            crate::StoreNumericField::SyncOpaqueUpdateWriterIdsUnchangedYdocHeadReadStoredAt,
        )?),
        writer_client_id: from_i64(
            client_id,
            crate::StoreNumericField::SyncOpaqueUpdateWriterIdsUnchangedYdocHeadReadClientId,
        )?,
    }))
}

fn continuous_writer_client_id_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    composed: &Update,
) -> Result<u64, StoreError> {
    let composed_clocks = composed.state_vector();
    let current = transaction
        .query_row(
            "SELECT client_id, next_clock FROM opaque_update_writer_ids
             WHERE scope_id = ?1 AND stream_id = ?2 AND is_current = 1",
            params![scope_id.as_str(), stream_id],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    if let Some((client_id, next_clock)) = current {
        let client_id = from_i64(
            client_id,
            crate::StoreNumericField::SyncOpaqueUpdateWriterIdsContinuousWriterClientIdInTransactionReadClientId,
        )?;
        if u64::from(composed_clocks.get(&ClientID::new(client_id))) == from_i64(next_clock, crate::StoreNumericField::SyncOpaqueUpdateWriterIdsContinuousWriterClientIdInTransactionReadNextClock)? {
            return Ok(client_id);
        }
        transaction.execute(
            "UPDATE opaque_update_writer_ids SET is_current = 0
             WHERE scope_id = ?1 AND stream_id = ?2 AND client_id = ?3",
            params![scope_id.as_str(), stream_id, to_i64(client_id, crate::StoreNumericField::SyncOpaqueUpdateWriterIdsContinuousWriterClientIdInTransactionWriteClientId)?],
        )?;
    }
    let mut present_clients = BTreeSet::new();
    collect_ydoc_client_ids(composed, &mut present_clients);
    loop {
        let client_id = random_ydoc_writer_client_id(&present_clients);
        let inserted = transaction.execute(
            "INSERT INTO opaque_update_writer_ids
               (scope_id, stream_id, client_id, next_clock, is_current)
             VALUES (?1, ?2, ?3, 0, 1)
             ON CONFLICT (scope_id, stream_id, client_id) DO NOTHING",
            params![scope_id.as_str(), stream_id, to_i64(client_id.get(), crate::StoreNumericField::SyncOpaqueUpdateWriterIdsContinuousWriterClientIdInTransactionWriteValue)?],
        )?;
        if inserted == 1 {
            return Ok(client_id.get());
        }
    }
}

pub(crate) fn advance_local_ydoc_writer_clocks_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    update_bytes: &[u8],
) -> Result<(), StoreError> {
    let writers = {
        let mut statement = transaction.prepare(
            "SELECT client_id, next_clock FROM opaque_update_writer_ids
             WHERE scope_id = ?1 AND stream_id = ?2",
        )?;
        let writers = statement
            .query_map(params![scope_id.as_str(), stream_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        writers
    };
    if writers.is_empty() {
        return Ok(());
    }
    let insertions = Update::decode_v1(update_bytes)
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::AdvanceWriterClocksRead(
                crate::StoreYdocReadFailure::from_read_error(&error),
            ),
        })?
        .insertions(true);
    for (client_id, next_clock) in writers {
        let client_id = from_i64(
            client_id,
            crate::StoreNumericField::SyncOpaqueUpdateWriterIdsAdvanceLocalYdocWriterClocksInTransactionReadClientId,
        )?;
        let next_clock = from_i64(
            next_clock,
            crate::StoreNumericField::SyncOpaqueUpdateWriterIdsAdvanceLocalYdocWriterClocksInTransactionReadNextClock,
        )?;
        let Some(ranges) = insertions.get(&ClientID::new(client_id)) else {
            continue;
        };
        let (first_clock, end_clock) = ranges
            .ranges()
            .fold((u32::MAX, 0_u32), |(first, end), range| {
                (first.min(range.start), end.max(range.end))
            });
        if u64::from(first_clock) < next_clock {
            return Err(StoreError::SequenceConflict {
                expected: next_clock,
                actual: u64::from(first_clock),
            });
        }
        transaction.execute(
            "UPDATE opaque_update_writer_ids SET next_clock = ?1
             WHERE scope_id = ?2 AND stream_id = ?3 AND client_id = ?4",
            params![
                to_i64(u64::from(end_clock), crate::StoreNumericField::SyncOpaqueUpdateWriterIdsAdvanceLocalYdocWriterClocksInTransactionWriteValue)?,
                scope_id.as_str(),
                stream_id,
                to_i64(client_id, crate::StoreNumericField::SyncOpaqueUpdateWriterIdsAdvanceLocalYdocWriterClocksInTransactionWriteClientId)?
            ],
        )?;
    }
    Ok(())
}
