use super::YJS_CLIENT_ID_LIMIT;
use crate::validation::required_text_is_invalid;
use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::sync::Arc;
use yrs::encoding::read::{Cursor, Error as YrsReadError, Read};
use yrs::updates::decoder::{Decode, Decoder};
use yrs::{Any, ClientID, Doc, ReadTxn, StateVector, Transact, Update, WriteTxn, ID};

use crate::{
    advance_local_ydoc_writer_clocks_in_transaction,
    finish_received_mls_application_in_transaction, from_i64,
    insert_sync_outbox_item_for_update_in_transaction, is_deleted_surface_stream_in_connection,
    prepare_received_mls_application_in_transaction, to_i64, validate_locator,
    validate_new_sync_outbox_item, validate_new_update, BootstrapOpaqueSnapshot,
    IdempotentOpaqueUpdateAppend, NewDocumentSyncOutboxItem, NewOpaqueUpdate, NewSyncOutboxItem,
    OpaqueUpdateAppendStatus, OpaqueUpdateCompaction, OpaqueUpdateCompactionCandidate,
    OpaqueUpdateCompactionOutcome, OpaqueUpdateCompactionReport, OpaqueUpdateCompactionState,
    OpaqueUpdateCompactionStatus, OpaqueUpdateCompositionQuarantine, ReceivedMlsApplicationOutcome,
    ReceivedMlsOpaqueUpdate, StoreError, StoredOpaqueUpdate, StoredSyncOutboxItem,
};

pub(crate) const OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER: u64 = 500;

pub(crate) const YDOC_COMPOSITION_INVALID_PARENT_REASON: &str = "ydoc-composition-invalid-parent";
pub(crate) const YDOC_ROW_UNDECODABLE_REASON: &str = "ydoc-row-undecodable";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpaqueUpdateBody {
    ReconstructableYdocHistory,
    UninterpretedBytes,
}

const OPAQUE_UPDATE_LOCAL_BASELINE_ORIGIN_PREFIX: &str = "opaque-update-local-baseline:v1:";
const OPAQUE_UPDATE_LOCAL_COMPACTION_DIGEST_DOMAIN: &[u8] =
    b"facets-opaque-update-local-compaction-v1\0";
const OPAQUE_UPDATE_LOCAL_COMPACTION_REQUEST_DOMAIN: &[u8] =
    b"facets-opaque-update-local-compaction-request-v1\0";

fn checkpoint_id(stored_at_unix_ms: u64, sequence: u64) -> String {
    format!("{stored_at_unix_ms}-{sequence}")
}

pub(crate) fn delete_opaque_update_and_mutation_ledger_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    sequence: u64,
) -> Result<usize, StoreError> {
    transaction.execute(
        "DELETE FROM opaque_update_mutation_ledger
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesDeleteOpaqueUpdateAndMutationLedgerInTransactionWriteSequence)?],
    )?;
    let deleted_update = transaction.execute(
        "DELETE FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesDeleteOpaqueUpdateAndMutationLedgerInTransactionWriteSequenceStep2)?],
    )?;
    Ok(deleted_update)
}

pub(crate) fn discard_opaque_update_keeping_mutation_tombstone_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    sequence: u64,
) -> Result<usize, StoreError> {
    transaction.execute(
        "UPDATE opaque_update_mutation_ledger
         SET sequence = NULL, checkpoint_id = NULL
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesDiscardOpaqueUpdateKeepingMutationTombstoneInTransactionWriteSequence)?],
    )?;
    let deleted_update = transaction.execute(
        "DELETE FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesDiscardOpaqueUpdateKeepingMutationTombstoneInTransactionWriteSequenceStep2)?],
    )?;
    Ok(deleted_update)
}

pub(crate) fn replace_opaque_update_bytes_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    sequence: u64,
    expected_origin_id: &str,
    expected_update_bytes: &[u8],
    replacement_update_bytes: &[u8],
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    if sequence == 0
        || required_text_is_invalid(expected_origin_id)
        || expected_update_bytes.is_empty()
        || replacement_update_bytes.is_empty()
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let changed = transaction.execute(
        "UPDATE opaque_updates
         SET update_bytes = ?1
         WHERE scope_id = ?2 AND stream_id = ?3 AND sequence = ?4
           AND origin_id = ?5 AND update_bytes = ?6",
        params![
            replacement_update_bytes,
            scope_id.as_str(),
            stream_id,
            to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesReplaceOpaqueUpdateBytesInTransactionWriteSequence)?,
            expected_origin_id,
            expected_update_bytes,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpaqueUpdateLocalBaselineMarker {
    covered_through_sequence: u64,
    required_update_set_sha256: String,
    baseline_update_sha256: String,
}

pub(crate) fn commit_received_mls_opaque_update_to_connection(
    connection: &mut Connection,
    received: ReceivedMlsOpaqueUpdate,
) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
    validate_new_update(&received.update)?;
    if received.update.scope_id != received.state.expected_epoch.scope_id
        || received.update.stream_id != received.state.logical_stream_id
        || received.state.logical_kind != facets_crypto::EnvelopeKind::Update
    {
        return Err(StoreError::InvalidKeyingState);
    }

    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    reject_deleted_surface_stream_append(
        &transaction,
        &received.update.scope_id,
        &received.update.stream_id,
    )?;
    if let Some(outcome) =
        prepare_received_mls_application_in_transaction(&transaction, &received.state)?
    {
        transaction.commit()?;
        return Ok(outcome);
    }

    let actual_head = read_head_sequence(
        &transaction,
        &received.update.scope_id,
        &received.update.stream_id,
    )?;
    validate_expected_after_sequence(actual_head, &received.update)?;
    let next_local_sequence =
        actual_head
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::SyncOpaqueUpdatesCommitReceivedMlsOpaqueUpdateToConnectionCheckRange, prior_cause: None })?;
    let ReceivedMlsOpaqueUpdate { state, update } = received;
    insert_update_in_transaction(
        &transaction,
        update,
        next_local_sequence,
        OpaqueUpdateBody::UninterpretedBytes,
    )?;
    finish_received_mls_application_in_transaction(&transaction, &state)?;
    transaction.commit()?;
    Ok(ReceivedMlsApplicationOutcome::Applied)
}

pub(crate) fn commit_received_mls_opaque_snapshot_to_connection(
    connection: &mut Connection,
    received: ReceivedMlsOpaqueUpdate,
) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
    validate_new_update(&received.update)?;
    if received.update.scope_id != received.state.expected_epoch.scope_id
        || received.update.stream_id != received.state.logical_stream_id
        || received.state.logical_kind != facets_crypto::EnvelopeKind::Snapshot
    {
        return Err(StoreError::InvalidKeyingState);
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_surface_stream_append(
        &transaction,
        &received.update.scope_id,
        &received.update.stream_id,
    )?;
    if let Some(outcome) =
        crate::prepare_received_mls_application_in_transaction(&transaction, &received.state)?
    {
        transaction.commit()?;
        return Ok(outcome);
    }
    let actual_head = read_head_sequence(
        &transaction,
        &received.update.scope_id,
        &received.update.stream_id,
    )?;
    let ReceivedMlsOpaqueUpdate { state, update } = received;
    let stored = if let Some(actual_head) = actual_head {
        validate_expected_after_sequence(Some(actual_head), &update)?;
        let next_local_sequence = actual_head.checked_add(1).ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncOpaqueUpdatesCommitReceivedMlsOpaqueSnapshotToConnectionCheckActualHead, prior_cause: None })?;
        insert_update_in_transaction(
            &transaction,
            update,
            next_local_sequence,
            OpaqueUpdateBody::UninterpretedBytes,
        )?
    } else {
        crate::insert_bootstrap_snapshot_in_transaction(
            &transaction,
            BootstrapOpaqueSnapshot {
                scope_id: update.scope_id,
                stream_id: update.stream_id,
                remote_sequence: state.relay_sequence,
                update_bytes: update.update_bytes,
                origin_id: update.origin_id,
            },
            OpaqueUpdateBody::UninterpretedBytes,
        )?
    };
    crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
    crate::bind_received_mls_application_effect_in_transaction(&transaction, &state, &stored)?;
    transaction.commit()?;
    Ok(ReceivedMlsApplicationOutcome::Applied)
}

pub(crate) fn append_update_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
) -> Result<StoredOpaqueUpdate, StoreError> {
    validate_new_update(&update)?;

    let transaction = connection.transaction()?;
    reject_deleted_surface_stream_append(&transaction, &update.scope_id, &update.stream_id)?;
    advance_local_ydoc_writer_clocks_in_transaction(
        &transaction,
        &update.scope_id,
        &update.stream_id,
        &update.update_bytes,
    )?;
    let sequence = next_local_update_sequence(&transaction, &update)?;
    let stored = insert_update_in_transaction(
        &transaction,
        update,
        sequence,
        OpaqueUpdateBody::UninterpretedBytes,
    )?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn append_idempotent_update_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
    append_idempotent_update_body_to_connection(
        connection,
        update,
        client_mutation_id,
        OpaqueUpdateBody::UninterpretedBytes,
    )
}

pub(crate) fn append_idempotent_ydoc_update_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
    append_idempotent_update_body_to_connection(
        connection,
        update,
        client_mutation_id,
        OpaqueUpdateBody::ReconstructableYdocHistory,
    )
}

fn append_idempotent_update_body_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
    body: OpaqueUpdateBody,
) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
    validate_new_update(&update)?;
    if crate::stream_holds_reconstructable_history(&update.stream_id) {
        crate::validate_local_native_sync_payload(&update.update_bytes)?;
    }

    let transaction = connection.transaction()?;
    reject_deleted_surface_stream_append(&transaction, &update.scope_id, &update.stream_id)?;
    if let Some(replayed) = replay_idempotent_append(&transaction, &update, client_mutation_id)? {
        transaction.commit()?;
        return Ok(replayed);
    }
    advance_local_ydoc_writer_clocks_in_transaction(
        &transaction,
        &update.scope_id,
        &update.stream_id,
        &update.update_bytes,
    )?;
    let sequence = next_local_update_sequence(&transaction, &update)?;
    let stored = insert_update_in_transaction(&transaction, update.clone(), sequence, body)?;
    insert_opaque_update_mutation_ledger_entry(&transaction, &update, client_mutation_id, &stored)?;
    transaction.commit()?;

    Ok(IdempotentOpaqueUpdateAppend {
        status: OpaqueUpdateAppendStatus::Applied,
        update: stored,
    })
}

pub(crate) fn replay_idempotent_update_from_connection(
    connection: &mut Connection,
    update: &NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<Option<IdempotentOpaqueUpdateAppend>, StoreError> {
    validate_new_update(update)?;

    let transaction = connection.transaction()?;
    let replayed = replay_idempotent_append(&transaction, update, client_mutation_id)?;
    transaction.commit()?;
    Ok(replayed)
}

pub(crate) fn load_idempotent_update_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<Option<StoredOpaqueUpdate>, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let transaction = connection.transaction()?;
    let Some(ledger) = load_opaque_update_mutation_ledger_entry(
        &transaction,
        scope_id,
        stream_id,
        client_mutation_id,
    )?
    else {
        return Ok(None);
    };
    let Some(sequence) = ledger.sequence else {
        return Err(StoreError::ClientMutationConflict);
    };
    let stored = load_update_by_sequence(&transaction, scope_id, stream_id, sequence)?.ok_or(
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::OpaqueUpdateMutationLedgerIsDangling,
        ),
    )?;
    transaction.commit()?;
    Ok(Some(stored))
}

pub(crate) fn load_confirmed_local_updates_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let transaction = connection.transaction()?;
    let updates = load_updates_through_sequence(&transaction, scope_id, stream_id, None)?;
    let unconfirmed = transaction
        .prepare(&format!(
            "SELECT local_update_sequence,
                    COALESCE(local_update_sequence_through, local_update_sequence)
             FROM sync_outbox
             WHERE scope_id = ?1
               AND local_update_sequence IS NOT NULL
               AND (
                     COALESCE(native_logical_stream_id, stream_id) = ?2
                     OR logical_document_id = ?2
                   )
               AND {}",
            crate::SYNC_OUTBOX_ROW_UNRECEIPTED
        ))?
        .query_map(params![scope_id.as_str(), stream_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?
        .map(|range| {
            let (first, through) = range?;
            Ok(from_i64(
                first,
                crate::StoreNumericField::SyncOpaqueUpdatesLoadConfirmedLocalUpdatesFromConnectionReadFirst,
            )?
                ..=from_i64(
                    through,
                    crate::StoreNumericField::SyncOpaqueUpdatesLoadConfirmedLocalUpdatesFromConnectionReadThrough,
                )?)
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    transaction.commit()?;
    Ok(updates
        .into_iter()
        .filter(|update| {
            !unconfirmed
                .iter()
                .any(|range| range.contains(&update.sequence))
        })
        .collect())
}

pub fn validate_ydoc_update(bytes: &[u8]) -> Result<(), StoreError> {
    let update = decode_ydoc_update(bytes)?;
    Doc::new().transact_mut().apply_update(update).map_err(
        |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    )
}

pub(crate) fn apply_ydoc_row(doc: &Doc, row: Update) -> Result<(), yrs::error::UpdateError> {
    let mut transaction = doc.transact_mut();
    if let Some(waiting) = transaction.store_mut().pending_update_mut() {
        for (writer, &clock) in row.state_vector_lower().iter() {
            if clock < waiting.missing.get(writer) {
                waiting.missing.set_min(*writer, clock);
            }
        }
    }
    transaction.apply_update(row)
}

pub(crate) fn compose_ydoc_row(doc: &Doc, bytes: &[u8]) -> Result<(), StoreError> {
    apply_ydoc_row(doc, decode_ydoc_update(bytes)?).map_err(
        |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    )
}

fn reconstruct_ydoc<'a>(updates: impl IntoIterator<Item = &'a [u8]>) -> Result<Doc, StoreError> {
    let doc = Doc::new();
    for bytes in updates {
        compose_ydoc_row(&doc, bytes)?;
    }
    Ok(doc)
}

fn first_uncomposable_ydoc_row(
    rows: &[StoredOpaqueUpdate],
) -> Option<(&StoredOpaqueUpdate, &'static str)> {
    let doc = Doc::new();
    for row in rows {
        let Ok(update) = Update::decode_v1(&row.update_bytes) else {
            return Some((row, YDOC_ROW_UNDECODABLE_REASON));
        };
        if let Err(yrs::error::UpdateError::InvalidParent(..)) = apply_ydoc_row(&doc, update) {
            return Some((row, YDOC_COMPOSITION_INVALID_PARENT_REASON));
        }
    }
    None
}

fn composition_retry_floor(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    let recorded = transaction
        .query_row(
            "SELECT ydoc_composition_failed_attempt_head,
                    ydoc_composition_quarantine_reason IS NOT NULL
             FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2
               AND ydoc_composition_failed_attempt_head IS NOT NULL
             ORDER BY ydoc_composition_failed_attempt_head DESC LIMIT 1",
            params![scope_id.as_str(), stream_id],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()?;
    let Some((attempt_head, quarantined_a_row)) = recorded else {
        return Ok(None);
    };
    let attempt_head = from_i64(
        attempt_head,
        crate::StoreNumericField::SyncOpaqueUpdatesCompositionRetryFloorReadAttemptHead,
    )?;
    Ok(Some(if quarantined_a_row {
        attempt_head
    } else {
        attempt_head
            .checked_add(OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER)
            .ok_or(StoreError::NumericRange {
                field: crate::StoreNumericField::SyncOpaqueUpdatesCompositionRetryFloorCheckAttemptHead, prior_cause: None })?
    }))
}

fn quarantine_uncomposable_ydoc_row_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    rows: &[StoredOpaqueUpdate],
) -> Result<OpaqueUpdateCompositionQuarantine, StoreError> {
    let head = read_head_sequence(transaction, scope_id, stream_id)?.unwrap_or(0);
    let failure = first_uncomposable_ydoc_row(rows);
    let sequence = failure.map(|(row, _)| row.sequence).unwrap_or(head);
    let reason = failure.map(|(_, reason)| reason);
    transaction.execute(
        "UPDATE opaque_updates
         SET ydoc_composition_quarantine_reason =
                 COALESCE(?4, ydoc_composition_quarantine_reason),
             ydoc_composition_failed_attempt_head = ?5
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesQuarantineUncomposableYdocRowInTransactionWriteSequence)?,
            reason,
            to_i64(head, crate::StoreNumericField::SyncOpaqueUpdatesQuarantineUncomposableYdocRowInTransactionWriteHead)?
        ],
    )?;
    let failed_attempts: i64 = transaction.query_row(
        "SELECT COUNT(ydoc_composition_failed_attempt_head) FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2",
        params![scope_id.as_str(), stream_id],
        |row| row.get(0),
    )?;
    Ok(OpaqueUpdateCompositionQuarantine {
        composition_failure: None,
        scope_id: scope_id.clone(),
        stream_id: stream_id.to_string(),
        sequence,
        reason,
        failed_attempts: from_i64(
            failed_attempts,
            crate::StoreNumericField::SyncOpaqueUpdatesQuarantineUncomposableYdocRowInTransactionReadFailedAttempts,
        )?,
    })
}

pub fn verified_ydoc_full_state(rows: &[StoredOpaqueUpdate]) -> Result<Vec<u8>, StoreError> {
    let stored = reconstruct_ydoc(rows.iter().map(|row| row.update_bytes.as_slice()))?;
    let original = stored.transact();
    let baseline = original.encode_state_as_update_v1(&StateVector::default());
    let rebuilt = reconstruct_ydoc([baseline.as_slice()])?;
    let candidate = rebuilt.transact();
    if !ydoc_baseline_carries_the_whole_state(&original, &candidate)? {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(baseline)
}

fn ydoc_bounded_diff_pieces<T: ReadTxn>(
    transaction: &T,
    cut_state: &StateVector,
    max_cut_bytes: usize,
) -> Option<Vec<Vec<u8>>> {
    let whole = transaction.encode_diff_v1(cut_state);
    if whole.len() <= max_cut_bytes {
        return Some(vec![whole]);
    }
    let current = transaction.state_vector();
    let mut advanced_clients = current
        .iter()
        .filter(|(client, clock)| cut_state.get(client) < **clock)
        .map(|(client, _)| *client)
        .collect::<Vec<_>>();
    advanced_clients.sort_unstable();
    let piece = |clients: &[yrs::ClientID]| {
        let mut piece_state = cut_state.clone();
        for (client, clock) in current.iter() {
            if !clients.contains(client) {
                piece_state.set_max(*client, *clock);
            }
        }
        transaction.encode_diff_v1(&piece_state)
    };
    let mut pieces = Vec::new();
    let mut packed_clients = Vec::new();
    let mut packed_piece: Option<Vec<u8>> = None;
    for client in advanced_clients {
        packed_clients.push(client);
        let candidate = piece(&packed_clients);
        if candidate.len() <= max_cut_bytes {
            packed_piece = Some(candidate);
            continue;
        }
        pieces.push(packed_piece.take()?);
        packed_clients = vec![client];
        let single = piece(&packed_clients);
        if single.len() > max_cut_bytes {
            return None;
        }
        packed_piece = Some(single);
    }
    pieces.extend(packed_piece);
    Some(pieces)
}

pub fn verified_ydoc_history_cuts(
    rows: &[StoredOpaqueUpdate],
    max_cut_bytes: usize,
) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
    let baseline = verified_ydoc_full_state(rows)?;
    let doc = Doc::new();
    let mut cuts = Vec::new();
    let mut cut_state = StateVector::default();
    let mut held_cut: Option<(Vec<u8>, StateVector)> = None;
    for row in rows {
        compose_ydoc_row(&doc, &row.update_bytes)?;
        let transaction = doc.transact();
        let diff = transaction.encode_diff_v1(&cut_state);
        if diff.len() <= max_cut_bytes {
            held_cut = Some((diff, transaction.state_vector()));
            continue;
        }
        if let Some((held_diff, held_state)) = held_cut.take() {
            cuts.push(held_diff);
            cut_state = held_state;
            let diff = transaction.encode_diff_v1(&cut_state);
            if diff.len() <= max_cut_bytes {
                held_cut = Some((diff, transaction.state_vector()));
                continue;
            }
        }
        let Some(pieces) = ydoc_bounded_diff_pieces(&transaction, &cut_state, max_cut_bytes) else {
            return Ok(None);
        };
        cuts.extend(pieces);
        cut_state = transaction.state_vector();
    }
    cuts.extend(held_cut.map(|(held_diff, _)| held_diff));
    let transaction = doc.transact();
    if transaction.has_missing_updates() {
        let pending = transaction.encode_state_as_update_v1(&transaction.state_vector());
        if pending.len() > max_cut_bytes {
            return Ok(None);
        }
        cuts.push(pending);
    }
    let expected = reconstruct_ydoc([baseline.as_slice()])?;
    let rebuilt = reconstruct_ydoc(cuts.iter().map(Vec::as_slice))?;
    if !ydoc_baseline_carries_the_whole_state(&expected.transact(), &rebuilt.transact())? {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(Some(cuts))
}

pub(crate) fn verified_ydoc_update_is_redundant_against_history(
    update_bytes: &[u8],
    history: &[StoredOpaqueUpdate],
) -> Result<bool, StoreError> {
    let current = reconstruct_ydoc(history.iter().map(|row| row.update_bytes.as_slice()))?;
    let merged = reconstruct_ydoc(
        history
            .iter()
            .map(|row| row.update_bytes.as_slice())
            .chain(std::iter::once(update_bytes)),
    )?;
    let current_transaction = current.transact();
    let merged_transaction = merged.transact();
    ydoc_baseline_carries_the_whole_state(&current_transaction, &merged_transaction)
}

pub(crate) fn ydoc_baseline_carries_the_whole_state<T: ReadTxn>(
    original: &T,
    candidate: &T,
) -> Result<bool, StoreError> {
    let original_state = original.state_vector();
    let candidate_state = candidate.state_vector();
    if original_state != candidate_state {
        return Ok(false);
    }
    let toward_candidate = decode_ydoc_update(&original.encode_diff_v1(&candidate_state))?;
    let toward_original = decode_ydoc_update(&candidate.encode_diff_v1(&original_state))?;
    if !toward_candidate.state_vector().is_empty() || !toward_original.state_vector().is_empty() {
        return Ok(false);
    }
    if original.snapshot().delete_set != candidate.snapshot().delete_set {
        return Ok(false);
    }
    let original_pending =
        decode_ydoc_update(&original.encode_state_as_update_v1(&original.state_vector()))?;
    let candidate_pending =
        decode_ydoc_update(&candidate.encode_state_as_update_v1(&candidate.state_vector()))?;
    Ok(
        original_pending.insertions(true) == candidate_pending.insertions(true)
            && original_pending.delete_set() == candidate_pending.delete_set(),
    )
}

pub(crate) fn decode_ydoc_update(bytes: &[u8]) -> Result<Update, StoreError> {
    let mut decoder = BoundedClientIdDecoderV1 {
        cursor: Cursor::new(bytes),
        refused: false,
        failure: None,
    };
    Update::decode(&mut decoder).map_err(|error| StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::BoundedYdocRead(decoder.failure.unwrap_or_else(|| {
            crate::StoreBoundedYdocReadFailure::Read(crate::StoreYdocReadFailure::from_read_error(
                &error,
            ))
        })),
    })
}

struct BoundedClientIdDecoderV1<'a> {
    cursor: Cursor<'a>,
    refused: bool,
    failure: Option<crate::StoreBoundedYdocReadFailure>,
}

impl BoundedClientIdDecoderV1<'_> {
    fn bounded_client_id(&mut self) -> Result<ClientID, YrsReadError> {
        let client_id: u64 = self.read_var()?;
        if client_id >= YJS_CLIENT_ID_LIMIT {
            self.failure = Some(crate::StoreBoundedYdocReadFailure::ClientIdTooLarge);
            return Err(YrsReadError::UnexpectedValue);
        }
        Ok(ClientID::new(client_id))
    }

    fn bounded_id(&mut self) -> Result<ID, YrsReadError> {
        let client_id = self.bounded_client_id()?;
        Ok(ID::new(client_id, self.read_var()?))
    }
}

impl Read for BoundedClientIdDecoderV1<'_> {
    fn read_u8(&mut self) -> Result<u8, YrsReadError> {
        if self.refused {
            return Err(YrsReadError::UnexpectedValue);
        }
        self.cursor.read_u8()
    }

    fn read_exact(&mut self, len: usize) -> Result<&[u8], YrsReadError> {
        if self.refused {
            return Err(YrsReadError::UnexpectedValue);
        }
        self.cursor.read_exact(len)
    }
}

impl Decoder for BoundedClientIdDecoderV1<'_> {
    fn reset_ds_cur_val(&mut self) {
        let mut next_delete_set_client = Cursor {
            buf: self.cursor.buf,
            next: self.cursor.next,
        };
        match next_delete_set_client.read_var::<u64>() {
            Ok(client_id) if client_id < YJS_CLIENT_ID_LIMIT => {}
            Ok(_) => {
                self.refused = true;
                self.failure = Some(crate::StoreBoundedYdocReadFailure::DeleteSetClientIdTooLarge);
            }
            Err(error) => {
                self.refused = true;
                self.failure = Some(crate::StoreBoundedYdocReadFailure::DeleteSetClientIdRead(
                    crate::StoreYdocReadFailure::from_read_error(&error),
                ));
            }
        }
    }

    fn read_ds_clock(&mut self) -> Result<u32, YrsReadError> {
        self.read_var()
    }

    fn read_ds_len(&mut self) -> Result<u32, YrsReadError> {
        self.read_var()
    }

    fn read_left_id(&mut self) -> Result<ID, YrsReadError> {
        self.bounded_id()
    }

    fn read_right_id(&mut self) -> Result<ID, YrsReadError> {
        self.bounded_id()
    }

    fn read_client(&mut self) -> Result<ClientID, YrsReadError> {
        self.bounded_client_id()
    }

    fn read_info(&mut self) -> Result<u8, YrsReadError> {
        self.read_u8()
    }

    fn read_parent_info(&mut self) -> Result<bool, YrsReadError> {
        Ok(self.read_var::<u32>()? == 1)
    }

    fn read_type_ref(&mut self) -> Result<u8, YrsReadError> {
        self.read_u8()
    }

    fn read_len(&mut self) -> Result<u32, YrsReadError> {
        self.read_var()
    }

    fn read_any(&mut self) -> Result<Any, YrsReadError> {
        Any::decode(self)
    }

    fn read_json(&mut self) -> Result<Any, YrsReadError> {
        Any::from_json(self.read_string()?)
    }

    fn read_key(&mut self) -> Result<Arc<str>, YrsReadError> {
        Ok(self.read_string()?.into())
    }

    fn read_to_end(&mut self) -> Result<&[u8], YrsReadError> {
        Ok(&self.cursor.buf[self.cursor.next..])
    }
}

struct OpaqueUpdateLocalBaseline {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
    covered_through_sequence: u64,
    required_update_set_sha256: String,
    baseline_cuts: Vec<Vec<u8>>,
    client_mutation_id: facets_crypto::ClientMutationId,
}

enum OpaqueUpdateCompactionPreparation {
    NotDue,
    Candidate(OpaqueUpdateLocalBaseline),
    QuarantinedComposition(OpaqueUpdateCompositionQuarantine),
}

fn prepare_opaque_update_compaction_from_snapshot(
    connection: &mut Connection,
    request: &OpaqueUpdateCompaction,
) -> Result<OpaqueUpdateCompactionPreparation, StoreError> {
    let transaction = connection.transaction()?;
    reject_deleted_surface_stream_append(&transaction, &request.scope_id, &request.stream_id)?;
    if !local_ydoc_compaction_due(&transaction, &request.scope_id, &request.stream_id)? {
        transaction.commit()?;
        return Ok(OpaqueUpdateCompactionPreparation::NotDue);
    }
    let mut rows =
        load_updates_through_sequence(&transaction, &request.scope_id, &request.stream_id, None)?;
    let Some(candidate) = opaque_update_compaction_state_from_rows(
        &transaction,
        &request.scope_id,
        &request.stream_id,
        &rows,
    )?
    .candidate
    else {
        transaction.commit()?;
        return Ok(OpaqueUpdateCompactionPreparation::NotDue);
    };
    rows.retain(|row| row.sequence <= candidate.covered_through_sequence);
    let max_cut_bytes = if crate::stream_holds_reconstructable_history(&request.stream_id) {
        facets_sync::MAX_MLS_APPLICATION_PAYLOAD_BYTES
    } else {
        usize::MAX
    };
    let baseline_cuts = match verified_ydoc_history_cuts(&rows, max_cut_bytes) {
        Ok(Some(baseline_cuts)) => baseline_cuts,
        Ok(None) => {
            transaction.commit()?;
            return Ok(OpaqueUpdateCompactionPreparation::NotDue);
        }
        Err(error) => {
            let mut quarantine = quarantine_uncomposable_ydoc_row_in_transaction(
                &transaction,
                &request.scope_id,
                &request.stream_id,
                &rows,
            )
            .map_err(|recovery| recovery.with_ydoc_composition_failure(error.clone()))?;
            transaction.commit().map_err(|recovery| {
                StoreError::from(recovery).with_ydoc_composition_failure(error.clone())
            })?;
            quarantine.composition_failure = Some(error);
            return Ok(OpaqueUpdateCompactionPreparation::QuarantinedComposition(
                quarantine,
            ));
        }
    };
    transaction.commit()?;
    Ok(OpaqueUpdateCompactionPreparation::Candidate(
        OpaqueUpdateLocalBaseline {
            scope_id: request.scope_id.clone(),
            stream_id: request.stream_id.clone(),
            covered_through_sequence: candidate.covered_through_sequence,
            client_mutation_id: validate_client_mutation_id(&format!(
                "host-ydoc-baseline:{}",
                candidate.required_update_set_sha256
            ))?,
            required_update_set_sha256: candidate.required_update_set_sha256,
            baseline_cuts,
        },
    ))
}

pub(crate) fn compact_opaque_update_history_to_connection(
    connection: &mut Connection,
    request: OpaqueUpdateCompaction,
) -> Result<OpaqueUpdateCompactionReport, StoreError> {
    validate_locator(&request.scope_id, &request.stream_id)?;
    let compaction = match prepare_opaque_update_compaction_from_snapshot(connection, &request)? {
        OpaqueUpdateCompactionPreparation::NotDue => {
            return Ok(OpaqueUpdateCompactionReport::NotDue)
        }
        OpaqueUpdateCompactionPreparation::QuarantinedComposition(quarantine) => {
            return Ok(OpaqueUpdateCompactionReport::QuarantinedComposition(
                quarantine,
            ))
        }
        OpaqueUpdateCompactionPreparation::Candidate(compaction) => compaction,
    };
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_surface_stream_append(
        &transaction,
        &compaction.scope_id,
        &compaction.stream_id,
    )?;
    let rows = load_updates_through_sequence(
        &transaction,
        &compaction.scope_id,
        &compaction.stream_id,
        Some(compaction.covered_through_sequence),
    )?;
    if opaque_update_compaction_digest(&compaction.scope_id, &compaction.stream_id, &rows)
        != compaction.required_update_set_sha256
        || rows.last().map(|row| row.sequence) != Some(compaction.covered_through_sequence)
        || first_unreceipted_local_update_sequence(
            &transaction,
            &compaction.scope_id,
            &compaction.stream_id,
        )?
        .is_some_and(|first| first <= compaction.covered_through_sequence)
    {
        transaction.commit()?;
        return Ok(OpaqueUpdateCompactionReport::NotDue);
    }
    let proposed_baseline = NewOpaqueUpdate {
        scope_id: compaction.scope_id.clone(),
        stream_id: compaction.stream_id.clone(),
        expected_after_sequence: None,
        update_bytes: opaque_update_compaction_request_fingerprint(&compaction),
        origin_id: None,
    };

    let mut deletable_sequences = Vec::new();
    let mut retained_outbox_update_count = 0_u64;
    let protected_sequences = outbox_protected_update_sequences(
        &transaction,
        &compaction.scope_id,
        &compaction.stream_id,
        compaction.covered_through_sequence,
    )?;
    for row in &rows {
        if protected_sequences.contains(&row.sequence) {
            retained_outbox_update_count = retained_outbox_update_count
                .checked_add(1)
                .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionCheckRetainedOutboxUpdateCount, prior_cause: None })?;
        } else {
            deletable_sequences.push(row.sequence);
        }
    }
    let Some(first_cut_offset) = deletable_sequences
        .len()
        .checked_sub(compaction.baseline_cuts.len())
    else {
        transaction.commit()?;
        return Ok(OpaqueUpdateCompactionReport::NotDue);
    };
    let cut_sequences = deletable_sequences[first_cut_offset..].to_vec();
    let (Some(&baseline_sequence), Some(baseline_update_bytes)) =
        (cut_sequences.last(), compaction.baseline_cuts.last())
    else {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    };
    let baseline_stored_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionCheckClock, prior_cause: None })?;
    let baseline_checkpoint_id = checkpoint_id(baseline_stored_at_unix_ms, baseline_sequence);
    let baseline_update_sha256 = facets_crypto::opaque_update_sha256_hex(baseline_update_bytes);
    let baseline_origin = opaque_update_local_baseline_origin(
        compaction.covered_through_sequence,
        &compaction.required_update_set_sha256,
        &baseline_update_sha256,
    );

    for sequence in &deletable_sequences {
        transaction.execute(
            "UPDATE opaque_update_mutation_ledger
             SET sequence = ?1, checkpoint_id = ?2
             WHERE scope_id = ?3 AND stream_id = ?4 AND sequence = ?5",
            params![
                to_i64(baseline_sequence, crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteBaselineSequence)?,
                &baseline_checkpoint_id,
                compaction.scope_id.as_str(),
                &compaction.stream_id,
                to_i64(*sequence, crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteSequence)?,
            ],
        )?;
    }
    let delete_sequences = deletable_sequences[..first_cut_offset]
        .iter()
        .copied()
        .map(|value| {
            to_i64(
                value,
                crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteValue,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !delete_sequences.is_empty() {
        let placeholders = vec!["?"; delete_sequences.len()].join(", ");
        let sql_scope_id = compaction.scope_id.as_str();
        let mut delete_params: Vec<&dyn rusqlite::ToSql> =
            vec![&sql_scope_id, &compaction.stream_id];
        delete_params.extend(
            delete_sequences
                .iter()
                .map(|value| value as &dyn rusqlite::ToSql),
        );
        transaction.execute(
            &format!(
                "DELETE FROM opaque_updates
                 WHERE scope_id = ?1 AND stream_id = ?2 AND sequence IN ({placeholders})"
            ),
            delete_params.as_slice(),
        )?;
    }
    for (sequence, cut_bytes) in cut_sequences.iter().zip(&compaction.baseline_cuts) {
        let origin_id = (*sequence == baseline_sequence).then_some(baseline_origin.as_str());
        transaction.execute(
            "DELETE FROM opaque_update_provenance
             WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
            params![
                compaction.scope_id.as_str(),
                &compaction.stream_id,
                to_i64(
                    *sequence,
                    crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteSequenceStep2
                )?,
            ],
        )?;
        transaction.execute(
            "UPDATE opaque_updates
             SET update_bytes = ?1, origin_id = ?2, stored_at_unix_ms = ?3, checkpoint_id = ?4
             WHERE scope_id = ?5 AND stream_id = ?6 AND sequence = ?7",
            params![
                cut_bytes,
                origin_id,
                to_i64(baseline_stored_at_unix_ms, crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteBaselineStoredAtUnixMs)?,
                checkpoint_id(baseline_stored_at_unix_ms, *sequence),
                compaction.scope_id.as_str(),
                &compaction.stream_id,
                to_i64(*sequence, crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionWriteSequenceStep3)?,
            ],
        )?;
    }
    record_opaque_update_provenance_in_transaction(
        &transaction,
        &compaction.scope_id,
        &compaction.stream_id,
        baseline_sequence,
        &baseline_origin,
    )?;
    let baseline = StoredOpaqueUpdate {
        scope_id: compaction.scope_id.clone(),
        stream_id: compaction.stream_id.clone(),
        sequence: baseline_sequence,
        update_bytes: baseline_update_bytes.clone(),
        origin_id: Some(baseline_origin),
        stored_at_unix_ms: baseline_stored_at_unix_ms,
        checkpoint_id: baseline_checkpoint_id,
    };
    insert_opaque_update_mutation_ledger_entry(
        &transaction,
        &proposed_baseline,
        &compaction.client_mutation_id,
        &baseline,
    )?;
    let latest = load_latest_update(&transaction, &compaction.scope_id, &compaction.stream_id)?;
    let deleted_update_count =
        u64::try_from(first_cut_offset).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncOpaqueUpdatesCompactOpaqueUpdateHistoryToConnectionCheckFirstCutOffset, prior_cause: None })?;
    transaction.commit()?;

    Ok(OpaqueUpdateCompactionReport::Applied(
        OpaqueUpdateCompactionOutcome {
            status: OpaqueUpdateCompactionStatus::Applied,
            baseline,
            latest,
            deleted_update_count,
            retained_outbox_update_count,
        },
    ))
}

pub(crate) fn append_update_and_sync_outbox_item_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
) -> Result<(StoredOpaqueUpdate, StoredSyncOutboxItem), StoreError> {
    validate_new_update(&update)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;

    let transaction = connection.transaction()?;
    reject_deleted_surface_stream_append(&transaction, &update.scope_id, &update.stream_id)?;
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    advance_local_ydoc_writer_clocks_in_transaction(
        &transaction,
        &update.scope_id,
        &update.stream_id,
        &update.update_bytes,
    )?;
    let local_update_sequence =
        actual_head
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::SyncOpaqueUpdatesAppendUpdateAndSyncOutboxItemToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        local_update_sequence,
        OpaqueUpdateBody::UninterpretedBytes,
    )?;
    let stored_outbox = insert_sync_outbox_item_for_update_in_transaction(
        &transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    transaction.commit()?;

    Ok((stored_update, stored_outbox))
}

pub(crate) fn append_idempotent_update_and_sync_outbox_item_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<(IdempotentOpaqueUpdateAppend, Option<StoredSyncOutboxItem>), StoreError> {
    validate_new_update(&update)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_surface_stream_append(&transaction, &update.scope_id, &update.stream_id)?;
    if let Some(replayed) = replay_idempotent_append(&transaction, &update, client_mutation_id)? {
        transaction.commit()?;
        return Ok((replayed, None));
    }
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    advance_local_ydoc_writer_clocks_in_transaction(
        &transaction,
        &update.scope_id,
        &update.stream_id,
        &update.update_bytes,
    )?;
    let local_update_sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncOpaqueUpdatesAppendIdempotentUpdateAndSyncOutboxItemToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update.clone(),
        local_update_sequence,
        OpaqueUpdateBody::UninterpretedBytes,
    )?;
    let stored_outbox = insert_sync_outbox_item_for_update_in_transaction(
        &transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    insert_opaque_update_mutation_ledger_entry(
        &transaction,
        &update,
        client_mutation_id,
        &stored_update,
    )?;
    transaction.commit()?;

    Ok((
        IdempotentOpaqueUpdateAppend {
            status: OpaqueUpdateAppendStatus::Applied,
            update: stored_update,
        },
        Some(stored_outbox),
    ))
}

pub(crate) fn append_idempotent_document_update_and_sync_outbox_item_to_connection(
    connection: &mut Connection,
    update: NewOpaqueUpdate,
    outbox: crate::DocumentSaveOutbox,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<(IdempotentOpaqueUpdateAppend, Vec<StoredSyncOutboxItem>), StoreError> {
    validate_new_update(&update)?;
    let (merge_into_waiting_head, outbox_items) = match outbox {
        crate::DocumentSaveOutbox::NewRows(items) => (false, items),
        crate::DocumentSaveOutbox::WaitingHead(item) => (true, vec![item]),
    };
    if outbox_items.is_empty() {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    validate_document_update_part_group(&outbox_items)?;
    let staged_body = if outbox_items.iter().any(|item| {
        matches!(
            item.body_kind,
            facets_crypto::ProjectDocumentBodyKind::Update
                | facets_crypto::ProjectDocumentBodyKind::UpdatePart
        )
    }) {
        OpaqueUpdateBody::ReconstructableYdocHistory
    } else {
        OpaqueUpdateBody::UninterpretedBytes
    };
    let headers = outbox_items
        .iter()
        .map(|item| {
            if update.scope_id != item.envelope.scope_id
                || update.stream_id != item.logical_document_id
            {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
            crate::validate_new_document_sync_outbox_item(item)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_surface_stream_append(&transaction, &update.scope_id, &update.stream_id)?;
    if crate::document_is_arriving_in_connection(&transaction, &update.scope_id, &update.stream_id)?
    {
        return Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::DocumentArriving,
            cause: crate::StoreSyncGateCause::Direct,
        });
    }
    if let Some(replayed) = replay_idempotent_append(&transaction, &update, client_mutation_id)? {
        let stored_outbox = crate::load_document_sync_outbox_item_for_local_update_from_connection(
            &transaction,
            &update.scope_id,
            &update.stream_id,
            replayed.update.sequence,
        )?;
        transaction.commit()?;
        return Ok((replayed, stored_outbox));
    }
    advance_local_ydoc_writer_clocks_in_transaction(
        &transaction,
        &update.scope_id,
        &update.stream_id,
        &update.update_bytes,
    )?;
    let sequence = next_local_update_sequence(&transaction, &update)?;
    let mut stored_outbox = Vec::with_capacity(outbox_items.len());
    let mut new_rows = Vec::with_capacity(outbox_items.len());
    for (item, header) in outbox_items.into_iter().zip(headers) {
        if merge_into_waiting_head {
            stored_outbox.push(
                crate::merge_document_sync_outbox_item_into_waiting_head_in_transaction(
                    &transaction,
                    item,
                    &header.author_device_id,
                    sequence,
                )?,
            );
        } else {
            new_rows.push((item, header));
        }
    }
    let stored_update =
        insert_update_in_transaction(&transaction, update.clone(), sequence, staged_body)?;
    for (item, header) in new_rows {
        stored_outbox.push(crate::insert_document_sync_outbox_item_in_transaction(
            &transaction,
            item,
            &header.author_device_id,
            sequence,
        )?);
    }
    let embedded_file_ids =
        super::document_file_references::embedded_file_ids_in_ydoc_update(&update.update_bytes);
    super::document_file_references::link_document_items_to_unpublished_file_creates_in_transaction(
        &transaction,
        &embedded_file_ids,
        &stored_outbox
            .iter()
            .map(|item| item.outbox_id)
            .collect::<Vec<_>>(),
    )?;
    insert_opaque_update_mutation_ledger_entry(
        &transaction,
        &update,
        client_mutation_id,
        &stored_update,
    )?;
    transaction.commit()?;
    Ok((
        IdempotentOpaqueUpdateAppend {
            status: OpaqueUpdateAppendStatus::Applied,
            update: stored_update,
        },
        stored_outbox,
    ))
}

fn validate_document_update_part_group(
    outbox_items: &[NewDocumentSyncOutboxItem],
) -> Result<(), StoreError> {
    let parts = outbox_items
        .iter()
        .filter_map(|item| item.update_part.as_ref())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Ok(());
    }
    if parts.len() != outbox_items.len() {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let group_digest = parts[0].group_digest;
    let part_count = parts[0].part_count;
    if part_count != outbox_items.len() as u64 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let mut seen = BTreeSet::new();
    for part in parts {
        if part.group_digest != group_digest
            || part.part_count != part_count
            || part.part_index == 0
            || part.part_index > part_count
            || !seen.insert(part.part_index)
        {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    Ok(())
}

pub(crate) fn insert_bootstrap_snapshot_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    snapshot: BootstrapOpaqueSnapshot,
    body: OpaqueUpdateBody,
) -> Result<StoredOpaqueUpdate, StoreError> {
    snapshot.validate()?;
    if body == OpaqueUpdateBody::ReconstructableYdocHistory
        || crate::stream_holds_reconstructable_history(&snapshot.stream_id)
    {
        validate_ydoc_update(&snapshot.update_bytes)?;
    }
    reject_deleted_surface_stream_append(transaction, &snapshot.scope_id, &snapshot.stream_id)?;
    let actual_head = read_head_sequence(transaction, &snapshot.scope_id, &snapshot.stream_id)?;
    if let Some(actual) = actual_head {
        return Err(StoreError::SequenceConflict {
            expected: 0,
            actual,
        });
    }

    let stored_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncOpaqueUpdatesInsertBootstrapSnapshotInTransactionCheckClock, prior_cause: None })?;
    let checkpoint_id = checkpoint_id(stored_at_unix_ms, snapshot.remote_sequence);
    transaction.execute(
        r#"
        INSERT INTO opaque_updates
          (scope_id, stream_id, sequence, update_bytes, origin_id, stored_at_unix_ms, checkpoint_id)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
        params![
            snapshot.scope_id.as_str(),
            &snapshot.stream_id,
            to_i64(snapshot.remote_sequence, crate::StoreNumericField::SyncOpaqueUpdatesInsertBootstrapSnapshotInTransactionWriteSnapshotRemoteSequence)?,
            &snapshot.update_bytes,
            &snapshot.origin_id,
            to_i64(stored_at_unix_ms, crate::StoreNumericField::SyncOpaqueUpdatesInsertBootstrapSnapshotInTransactionWriteStoredAtUnixMs)?,
            &checkpoint_id,
        ],
    )?;
    Ok(StoredOpaqueUpdate {
        scope_id: snapshot.scope_id,
        stream_id: snapshot.stream_id,
        sequence: snapshot.remote_sequence,
        update_bytes: snapshot.update_bytes,
        origin_id: snapshot.origin_id,
        stored_at_unix_ms,
        checkpoint_id,
    })
}

pub(crate) fn replay_updates_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    after_sequence: Option<u64>,
    limit: Option<usize>,
) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
    validate_locator(scope_id, stream_id)?;

    let transaction = connection.transaction()?;
    let min_sequence = to_i64(
        after_sequence.unwrap_or(0),
        crate::StoreNumericField::SyncOpaqueUpdatesReplayUpdatesFromConnectionWriteAfterSequence,
    )?;
    let row_limit = match limit {
        Some(limit) => {
            i64::try_from(limit).map_err(|std::num::TryFromIntError { .. }| {
                StoreError::NumericRange {
            field: crate::StoreNumericField::SyncOpaqueUpdatesReplayUpdatesFromConnectionCheckLimit,
            prior_cause: None,
        }
            })?
        }
        None => i64::MAX,
    };
    let updates = {
        let mut statement = transaction.prepare(
            r#"
            SELECT scope_id, stream_id, sequence, update_bytes, origin_id, stored_at_unix_ms, checkpoint_id
            FROM opaque_updates
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND sequence > ?3
              AND ydoc_composition_quarantine_reason IS NULL
            ORDER BY sequence ASC
            LIMIT ?4
            "#,
        )?;

        let mut rows = statement.query(params![
            scope_id.as_str(),
            stream_id,
            min_sequence,
            row_limit
        ])?;
        let mut updates = Vec::new();
        while let Some(row) = rows.next()? {
            updates.push(StoredOpaqueUpdate {
                scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
                stream_id: row.get("stream_id")?,
                sequence: from_i64(
                    row.get("sequence")?,
                    crate::StoreNumericField::SyncOpaqueUpdatesReplayUpdatesFromConnectionReadSequence,
                )?,
                update_bytes: row.get("update_bytes")?,
                origin_id: row.get("origin_id")?,
                stored_at_unix_ms: from_i64(
                    row.get("stored_at_unix_ms")?,
                    crate::StoreNumericField::SyncOpaqueUpdatesReplayUpdatesFromConnectionReadStoredAtUnixMs,
                )?,
                checkpoint_id: row.get("checkpoint_id")?,
            });
        }
        updates
    };
    transaction.commit()?;

    Ok(updates)
}

pub(crate) fn load_opaque_update_shapes_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Vec<crate::OpaqueUpdateShape>, StoreError> {
    let mut statement = connection.prepare_cached(
        r#"
        SELECT sequence, length(update_bytes)
        FROM opaque_updates
        WHERE scope_id = ?1
          AND stream_id = ?2
          AND sequence NOT IN (
            SELECT sequence FROM opaque_updates
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND ydoc_composition_quarantine_reason IS NOT NULL
          )
        ORDER BY sequence ASC
        "#,
    )?;
    let shapes = statement
        .query_map(params![scope_id.as_str(), stream_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?
        .map(|row| {
            let (sequence, update_len) = row?;
            Ok(crate::OpaqueUpdateShape {
                sequence: from_i64(
                    sequence,
                    crate::StoreNumericField::SyncOpaqueUpdatesLoadOpaqueUpdateShapesFromConnectionReadSequence,
                )?,
                update_len: from_i64(
                    update_len,
                    crate::StoreNumericField::SyncOpaqueUpdatesLoadOpaqueUpdateShapesFromConnectionReadUpdateLen,
                )?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok(shapes)
}

pub(crate) fn read_head_sequence(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    let sequence = connection.query_row(
        r#"
        SELECT MAX(sequence)
        FROM opaque_updates
        WHERE scope_id = ?1 AND stream_id = ?2
        "#,
        params![scope_id.as_str(), stream_id],
        |row| row.get::<_, Option<i64>>(0),
    )?;

    sequence
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncOpaqueUpdatesReadHeadSequenceReadValue,
            )
        })
        .transpose()
}

fn next_local_update_sequence(
    connection: &Connection,
    update: &NewOpaqueUpdate,
) -> Result<u64, StoreError> {
    let actual_head = read_head_sequence(connection, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, update)?;

    actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncOpaqueUpdatesNextLocalUpdateSequenceCheckRange,
            prior_cause: None,
        })
}

pub(crate) fn validate_expected_after_sequence(
    actual_head: Option<u64>,
    update: &NewOpaqueUpdate,
) -> Result<(), StoreError> {
    if let Some(expected) = update.expected_after_sequence {
        let expected_matches_empty_stream = actual_head.is_none() && expected == 0;
        if actual_head != Some(expected) && !expected_matches_empty_stream {
            return Err(StoreError::SequenceConflict {
                expected,
                actual: actual_head.unwrap_or(0),
            });
        }
    }
    Ok(())
}

pub fn validate_client_mutation_id(
    client_mutation_id: &str,
) -> Result<facets_crypto::ClientMutationId, StoreError> {
    facets_crypto::ClientMutationId::parse(client_mutation_id).map_err(|error| match error {
        facets_crypto::ClientMutationIdError::TooLong => StoreError::ClientMutationConflict,
        facets_crypto::ClientMutationIdError::Empty
        | facets_crypto::ClientMutationIdError::ForbiddenByte => StoreError::EmptyClientMutationId,
    })
}

pub(crate) fn load_updates_through_sequence(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    covered_through_sequence: Option<u64>,
) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
    let mut statement = transaction.prepare(
        r#"
        SELECT scope_id, stream_id, sequence, update_bytes, origin_id, stored_at_unix_ms, checkpoint_id
        FROM opaque_updates
        WHERE scope_id = ?1
          AND stream_id = ?2
          AND (?3 IS NULL OR sequence <= ?3)
          AND ydoc_composition_quarantine_reason IS NULL
        ORDER BY sequence ASC
        "#,
    )?;
    let covered_through_sequence = covered_through_sequence
        .map(|value| {
            to_i64(
                value,
                crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdatesThroughSequenceWriteValue,
            )
        })
        .transpose()?;
    let mut rows = statement.query(params![
        scope_id.as_str(),
        stream_id,
        covered_through_sequence
    ])?;
    let mut updates = Vec::new();
    while let Some(row) = rows.next()? {
        updates.push(StoredOpaqueUpdate {
            scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
            stream_id: row.get("stream_id")?,
            sequence: from_i64(
                row.get("sequence")?,
                crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdatesThroughSequenceReadSequence,
            )?,
            update_bytes: row.get("update_bytes")?,
            origin_id: row.get("origin_id")?,
            stored_at_unix_ms: from_i64(
                row.get("stored_at_unix_ms")?,
                crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdatesThroughSequenceReadStoredAtUnixMs,
            )?,
            checkpoint_id: row.get("checkpoint_id")?,
        });
    }
    Ok(updates)
}

fn local_ydoc_compaction_due(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<bool, StoreError> {
    let unreceipted_floor =
        match first_unreceipted_local_update_sequence(transaction, scope_id, stream_id)? {
            Some(first) => to_i64(
                first,
                crate::StoreNumericField::SyncOpaqueUpdatesLocalYdocCompactionDueWriteFirst,
            )?,
            None => i64::MAX,
        };
    let count_after = |cutoff| -> Result<u64, StoreError> {
        let count: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM (SELECT sequence FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2 AND sequence > ?3 AND sequence < ?5
               AND ydoc_composition_quarantine_reason IS NULL LIMIT ?4)",
            params![
                scope_id.as_str(),
                stream_id,
                to_i64(cutoff, crate::StoreNumericField::SyncOpaqueUpdatesLocalYdocCompactionDueWriteCutoff)?,
                to_i64(OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER, crate::StoreNumericField::SyncOpaqueUpdatesLocalYdocCompactionDueWriteOpaqueUpdateLocalBaselineTrigger)?,
                unreceipted_floor,
            ],
            |row| row.get(0),
        )?;
        from_i64(
            count,
            crate::StoreNumericField::SyncOpaqueUpdatesLocalYdocCompactionDueReadCount,
        )
    };
    if count_after(0)? < OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER {
        return Ok(false);
    }
    if let Some(floor) = composition_retry_floor(transaction, scope_id, stream_id)? {
        if read_head_sequence(transaction, scope_id, stream_id)?.unwrap_or(0) <= floor {
            return Ok(false);
        }
    }
    let marker_sequences = {
        let mut query = transaction.prepare(
            "SELECT sequence FROM opaque_updates WHERE scope_id = ?1 AND stream_id = ?2
             AND origin_id LIKE ?3 ORDER BY sequence DESC",
        )?;
        let sequences = query
            .query_map(
                params![
                    scope_id.as_str(),
                    stream_id,
                    format!("{OPAQUE_UPDATE_LOCAL_BASELINE_ORIGIN_PREFIX}%")
                ],
                |row| row.get::<_, i64>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        sequences
    };
    let mut cutoff = 0;
    for sequence in marker_sequences {
        let row = load_update_by_sequence(
            transaction,
            scope_id,
            stream_id,
            from_i64(
                sequence,
                crate::StoreNumericField::SyncOpaqueUpdatesLocalYdocCompactionDueReadSequence,
            )?,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if let Some(marker) = authenticated_opaque_update_local_baseline_marker(transaction, &row)?
        {
            cutoff = cutoff.max(marker.covered_through_sequence);
        }
    }
    Ok(count_after(cutoff)? >= OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER)
}

fn opaque_update_compaction_state_from_rows(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    rows: &[StoredOpaqueUpdate],
) -> Result<OpaqueUpdateCompactionState, StoreError> {
    let mut last_baseline_cutoff = 0_u64;
    for row in rows {
        let Some(marker) = authenticated_opaque_update_local_baseline_marker(transaction, row)?
        else {
            continue;
        };
        last_baseline_cutoff = last_baseline_cutoff.max(marker.covered_through_sequence);
    }

    let persisted_updates_since_baseline = u64::try_from(
        rows.iter()
            .filter(|row| row.sequence > last_baseline_cutoff)
            .count(),
    )
    .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncOpaqueUpdatesOpaqueUpdateCompactionStateFromRowsCheckRowsIter, prior_cause: None })?;
    if !local_ydoc_compaction_due(transaction, scope_id, stream_id)? {
        return Ok(OpaqueUpdateCompactionState {
            persisted_updates_since_baseline,
            candidate: None,
        });
    }

    let first_unreceipted =
        first_unreceipted_local_update_sequence(transaction, scope_id, stream_id)?;
    let folded = &rows
        [..rows.partition_point(|row| first_unreceipted.is_none_or(|first| row.sequence < first))];
    let covered_through_sequence =
        folded
            .last()
            .map(|row| row.sequence)
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?;
    let protected_sequences = outbox_protected_update_sequences(
        transaction,
        scope_id,
        stream_id,
        covered_through_sequence,
    )?;
    let deletable_update_count = folded
        .iter()
        .filter(|row| !protected_sequences.contains(&row.sequence))
        .count();
    let candidate = (deletable_update_count > 0).then(|| OpaqueUpdateCompactionCandidate {
        covered_through_sequence,
        required_update_set_sha256: opaque_update_compaction_digest(scope_id, stream_id, folded),
    });

    Ok(OpaqueUpdateCompactionState {
        persisted_updates_since_baseline,
        candidate,
    })
}

fn first_unreceipted_local_update_sequence(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    let first = transaction.query_row(
        &format!(
            "SELECT MIN(first_unreceipted) FROM (
               SELECT MIN(local_update_sequence) AS first_unreceipted
               FROM sync_outbox
               WHERE scope_id = ?1
                 AND COALESCE(native_logical_stream_id, stream_id) = ?2
                 AND local_update_sequence IS NOT NULL
                 AND {unreceipted}
               UNION ALL
               SELECT MIN(local_update_sequence) AS first_unreceipted
               FROM sync_outbox
               WHERE scope_id = ?1
                 AND logical_document_id = ?2
                 AND local_update_sequence IS NOT NULL
                 AND {unreceipted}
             )",
            unreceipted = crate::SYNC_OUTBOX_ROW_UNRECEIPTED
        ),
        params![scope_id.as_str(), stream_id],
        |row| row.get::<_, Option<i64>>(0),
    )?;
    first
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncOpaqueUpdatesFirstUnreceiptedLocalUpdateSequenceReadValue,
            )
        })
        .transpose()
}

fn outbox_protected_update_sequences(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    covered_through_sequence: u64,
) -> Result<BTreeSet<u64>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT local_update_sequence,
                COALESCE(local_update_sequence_through, local_update_sequence)
         FROM sync_outbox
         WHERE scope_id = ?1
           AND local_update_sequence <= ?2
           AND (
                 COALESCE(native_logical_stream_id, stream_id) = ?3
                 OR logical_document_id = ?3
               )",
    )?;
    let ranges = statement
        .query_map(
            params![
                scope_id.as_str(),
                to_i64(covered_through_sequence, crate::StoreNumericField::SyncOpaqueUpdatesOutboxProtectedUpdateSequencesWriteCoveredThroughSequence)?,
                stream_id
            ],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut protected_sequences = BTreeSet::new();
    for (first, through) in ranges {
        protected_sequences.extend(
            from_i64(
                first,
                crate::StoreNumericField::SyncOpaqueUpdatesOutboxProtectedUpdateSequencesReadFirst,
            )?
                ..=from_i64(
                    through,
                    crate::StoreNumericField::SyncOpaqueUpdatesOutboxProtectedUpdateSequencesReadThrough,
                )?
                .min(covered_through_sequence),
        );
    }
    Ok(protected_sequences)
}

fn opaque_update_compaction_digest(
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    rows: &[StoredOpaqueUpdate],
) -> String {
    let mut digest = facets_crypto::OpaqueUpdateCompactionHasher::new();
    digest.update(OPAQUE_UPDATE_LOCAL_COMPACTION_DIGEST_DOMAIN);
    digest.update((scope_id.len() as u64).to_be_bytes());
    digest.update(scope_id.as_bytes());
    digest.update((stream_id.len() as u64).to_be_bytes());
    digest.update(stream_id.as_bytes());
    for row in rows {
        digest.update(row.sequence.to_be_bytes());
        digest.update((row.update_bytes.len() as u64).to_be_bytes());
        digest.update(&row.update_bytes);
        match row.origin_id.as_deref() {
            Some(origin_id) => {
                digest.update([1]);
                digest.update((origin_id.len() as u64).to_be_bytes());
                digest.update(origin_id.as_bytes());
            }
            None => digest.update([0]),
        }
    }
    digest.finalize_hex()
}

fn opaque_update_compaction_request_fingerprint(compaction: &OpaqueUpdateLocalBaseline) -> Vec<u8> {
    let mut fingerprint = Vec::new();
    fingerprint.extend_from_slice(OPAQUE_UPDATE_LOCAL_COMPACTION_REQUEST_DOMAIN);
    fingerprint.extend_from_slice(&compaction.covered_through_sequence.to_be_bytes());
    fingerprint.extend_from_slice(compaction.required_update_set_sha256.as_bytes());
    for cut in &compaction.baseline_cuts {
        fingerprint.extend_from_slice(&(cut.len() as u64).to_be_bytes());
        fingerprint.extend_from_slice(cut);
    }
    fingerprint
}

fn opaque_update_local_baseline_origin(
    covered_through_sequence: u64,
    required_update_set_sha256: &str,
    baseline_update_sha256: &str,
) -> String {
    format!(
        "{OPAQUE_UPDATE_LOCAL_BASELINE_ORIGIN_PREFIX}{covered_through_sequence}:{required_update_set_sha256}:{baseline_update_sha256}"
    )
}

fn parse_opaque_update_local_baseline_origin(
    origin_id: &str,
) -> Result<Option<OpaqueUpdateLocalBaselineMarker>, StoreError> {
    let Some(encoded) = origin_id.strip_prefix(OPAQUE_UPDATE_LOCAL_BASELINE_ORIGIN_PREFIX) else {
        return Ok(None);
    };
    let mut fields = encoded.split(':');
    let encoded_sequence = fields.next().ok_or(StoreError::Validation(
        crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
            cause: crate::StoreOpaqueBaselineSequenceCause::Missing,
        },
    ))?;
    let covered_through_sequence = encoded_sequence.parse::<u64>().map_err(|error| {
        StoreError::Validation(
            crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                cause: crate::StoreOpaqueBaselineSequenceCause::from_int_parse_error(&error),
            },
        )
    })?;
    if covered_through_sequence == 0 {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                cause: crate::StoreOpaqueBaselineSequenceCause::Zero,
            },
        ));
    }
    let required_update_set_sha256 = fields
        .next()
        .ok_or({
            StoreError::Validation(
                crate::StoreValidationFailure::OpaqueUpdateBaselineSequenceMissing,
            )
        })?
        .to_string();
    let baseline_update_sha256 = fields
        .next()
        .ok_or({
            StoreError::Validation(
                crate::StoreValidationFailure::OpaqueUpdateBaselineSequenceInvalid,
            )
        })?
        .to_string();
    if fields.next().is_some() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::OpaqueUpdateBaselineShapeInvalid,
        ));
    }
    crate::validate_sha256_hex(&required_update_set_sha256)?;
    crate::validate_sha256_hex(&baseline_update_sha256)?;
    Ok(Some(OpaqueUpdateLocalBaselineMarker {
        covered_through_sequence,
        required_update_set_sha256,
        baseline_update_sha256,
    }))
}

fn authenticated_opaque_update_local_baseline_marker(
    transaction: &rusqlite::Transaction<'_>,
    row: &StoredOpaqueUpdate,
) -> Result<Option<OpaqueUpdateLocalBaselineMarker>, StoreError> {
    let Some(origin_id) = row.origin_id.as_deref() else {
        return Ok(None);
    };
    if !origin_id.starts_with(OPAQUE_UPDATE_LOCAL_BASELINE_ORIGIN_PREFIX) {
        return Ok(None);
    }
    let has_relinked_mutation_identity = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM opaque_update_mutation_ledger
           WHERE scope_id = ?1
             AND stream_id = ?2
             AND sequence = ?3
             AND checkpoint_id = ?4
             AND update_sha256_hex <> ?5
         )",
        params![
            row.scope_id.as_str(),
            &row.stream_id,
            to_i64(row.sequence, crate::StoreNumericField::SyncOpaqueUpdatesAuthenticatedOpaqueUpdateLocalBaselineMarkerWriteSequence)?,
            &row.checkpoint_id,
            facets_crypto::opaque_update_sha256_hex(&row.update_bytes),
        ],
        |result| result.get::<_, bool>(0),
    )?;
    if !has_relinked_mutation_identity {
        return Ok(None);
    }
    let marker = parse_opaque_update_local_baseline_origin(origin_id)?;
    Ok(marker.filter(|marker| {
        marker.baseline_update_sha256 == facets_crypto::opaque_update_sha256_hex(&row.update_bytes)
    }))
}

pub(crate) fn replay_idempotent_append(
    transaction: &rusqlite::Transaction<'_>,
    update: &NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<Option<IdempotentOpaqueUpdateAppend>, StoreError> {
    let Some(ledger) = load_opaque_update_mutation_ledger_entry(
        transaction,
        &update.scope_id,
        &update.stream_id,
        client_mutation_id,
    )?
    else {
        return Ok(None);
    };
    let update_hash = facets_crypto::opaque_update_sha256_hex(&update.update_bytes);
    if ledger.update_sha256_hex != update_hash {
        return Err(StoreError::ClientMutationConflict);
    }
    let Some((sequence, checkpoint_id)) = ledger.sequence.zip(ledger.checkpoint_id) else {
        return Err(StoreError::ClientMutationConflict);
    };
    let stored =
        load_update_by_sequence(transaction, &update.scope_id, &update.stream_id, sequence)?
            .ok_or({
                StoreError::InvariantViolation(
                    crate::StoreInvariantFailure::OpaqueUpdateMutationLedgerIsDangling,
                )
            })?;
    if checkpoint_id != stored.checkpoint_id {
        return Err(StoreError::InvariantViolation(
            crate::StoreInvariantFailure::OpaqueUpdateMutationLedgerCheckpointIsDangling,
        ));
    }
    if facets_crypto::opaque_update_sha256_hex(&stored.update_bytes) != update_hash
        && authenticated_opaque_update_local_baseline_marker(transaction, &stored)?.is_none()
    {
        return Err(StoreError::ClientMutationConflict);
    }

    Ok(Some(IdempotentOpaqueUpdateAppend {
        status: OpaqueUpdateAppendStatus::Replayed,
        update: stored,
    }))
}

struct OpaqueUpdateMutationLedgerEntry {
    update_sha256_hex: String,
    sequence: Option<u64>,
    checkpoint_id: Option<String>,
}

fn load_opaque_update_mutation_ledger_entry(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<Option<OpaqueUpdateMutationLedgerEntry>, StoreError> {
    let row = transaction
        .query_row(
            r#"
            SELECT update_sha256_hex, sequence, checkpoint_id
            FROM opaque_update_mutation_ledger
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND client_mutation_id = ?3
            "#,
            params![scope_id.as_str(), stream_id, client_mutation_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, String>("update_sha256_hex")?,
                    row.get::<_, Option<i64>>("sequence")?,
                    row.get::<_, Option<String>>("checkpoint_id")?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?;

    row.map(|(update_sha256_hex, sequence, checkpoint_id)| {
        Ok(OpaqueUpdateMutationLedgerEntry {
            update_sha256_hex,
            sequence: sequence.map(|value| from_i64(value, crate::StoreNumericField::SyncOpaqueUpdatesLoadOpaqueUpdateMutationLedgerEntryReadValue)).transpose()?,
            checkpoint_id,
        })
    })
    .transpose()
}

pub(crate) fn load_update_by_sequence(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    sequence: u64,
) -> Result<Option<StoredOpaqueUpdate>, StoreError> {
    let row = transaction
        .query_row(
            r#"
            SELECT scope_id, stream_id, sequence, update_bytes, origin_id, stored_at_unix_ms, checkpoint_id
            FROM opaque_updates
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND sequence = ?3
            "#,
            params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdateBySequenceWriteSequence)?],
            |row| {
                Ok((
                    row.get::<_, String>("scope_id")?,
                    row.get::<_, String>("stream_id")?,
                    row.get::<_, i64>("sequence")?,
                    row.get::<_, Vec<u8>>("update_bytes")?,
                    row.get::<_, Option<String>>("origin_id")?,
                    row.get::<_, i64>("stored_at_unix_ms")?,
                    row.get::<_, String>("checkpoint_id")?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?;

    row.map(
        |(
            scope_id,
            stream_id,
            sequence,
            update_bytes,
            origin_id,
            stored_at_unix_ms,
            checkpoint_id,
        )| {
            Ok(StoredOpaqueUpdate {
                scope_id: scope_id.into(),
                stream_id,
                sequence: from_i64(
                    sequence,
                    crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdateBySequenceReadSequence,
                )?,
                update_bytes,
                origin_id,
                stored_at_unix_ms: from_i64(
                    stored_at_unix_ms,
                    crate::StoreNumericField::SyncOpaqueUpdatesLoadUpdateBySequenceReadStoredAtUnixMs,
                )?,
                checkpoint_id,
            })
        },
    )
    .transpose()
}

fn load_latest_update(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<StoredOpaqueUpdate, StoreError> {
    let sequence = read_head_sequence(transaction, scope_id, stream_id)?.ok_or(
        StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        },
    )?;
    load_update_by_sequence(transaction, scope_id, stream_id, sequence)?.ok_or(
        StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        },
    )
}

pub(crate) fn insert_opaque_update_mutation_ledger_entry(
    transaction: &rusqlite::Transaction<'_>,
    update: &NewOpaqueUpdate,
    client_mutation_id: &facets_crypto::ClientMutationId,
    stored: &StoredOpaqueUpdate,
) -> Result<(), StoreError> {
    transaction.execute(
        r#"
        INSERT INTO opaque_update_mutation_ledger
          (scope_id, stream_id, client_mutation_id, update_sha256_hex, sequence, checkpoint_id, committed_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
        params![
            update.scope_id.as_str(),
            &update.stream_id,
            client_mutation_id.as_str(),
            facets_crypto::opaque_update_sha256_hex(&update.update_bytes),
            to_i64(stored.sequence, crate::StoreNumericField::SyncOpaqueUpdatesInsertOpaqueUpdateMutationLedgerEntryWriteSequence)?,
            &stored.checkpoint_id,
            to_i64(stored.stored_at_unix_ms, crate::StoreNumericField::SyncOpaqueUpdatesInsertOpaqueUpdateMutationLedgerEntryWriteStoredAtUnixMs)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn mark_opaque_update_alerts_members_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    client_mutation_id: &str,
    only_accounts: &[String],
) -> Result<(), StoreError> {
    let only_accounts = (!only_accounts.is_empty())
        .then(|| serde_json::Value::from(only_accounts.to_vec()).to_string());
    connection.execute(
        "UPDATE opaque_update_mutation_ledger SET alerts_members = 1, alert_account_subjects = ?4
         WHERE scope_id = ?1 AND stream_id = ?2 AND client_mutation_id = ?3",
        params![
            scope_id.as_str(),
            stream_id,
            client_mutation_id,
            only_accounts
        ],
    )?;
    Ok(())
}

pub(crate) fn reject_deleted_surface_stream_append(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    if is_deleted_surface_stream_in_connection(connection, scope_id, stream_id)? {
        return Err(StoreError::DeletedSurfaceStream);
    }
    Ok(())
}

pub(crate) fn insert_update_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    update: NewOpaqueUpdate,
    sequence: u64,
    body: OpaqueUpdateBody,
) -> Result<StoredOpaqueUpdate, StoreError> {
    if body == OpaqueUpdateBody::ReconstructableYdocHistory
        || crate::stream_holds_reconstructable_history(&update.stream_id)
    {
        validate_ydoc_update(&update.update_bytes)?;
    }
    let stored_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncOpaqueUpdatesInsertUpdateInTransactionCheckClock,
            prior_cause: None,
        })?;
    let checkpoint_id = checkpoint_id(stored_at_unix_ms, sequence);

    transaction.execute(
        r#"
        INSERT INTO opaque_updates
          (scope_id, stream_id, sequence, update_bytes, origin_id, stored_at_unix_ms, checkpoint_id)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
        params![
            update.scope_id.as_str(),
            &update.stream_id,
            to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesInsertUpdateInTransactionWriteSequence)?,
            &update.update_bytes,
            &update.origin_id,
            to_i64(stored_at_unix_ms, crate::StoreNumericField::SyncOpaqueUpdatesInsertUpdateInTransactionWriteStoredAtUnixMs)?,
            &checkpoint_id,
        ],
    )?;
    if let Some(origin_id) = update.origin_id.as_deref() {
        record_opaque_update_provenance_in_transaction(
            transaction,
            &update.scope_id,
            &update.stream_id,
            sequence,
            origin_id,
        )?;
    }

    Ok(StoredOpaqueUpdate {
        scope_id: update.scope_id,
        stream_id: update.stream_id,
        sequence,
        update_bytes: update.update_bytes,
        origin_id: update.origin_id,
        stored_at_unix_ms,
        checkpoint_id,
    })
}

pub(crate) fn record_opaque_update_provenance_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    sequence: u64,
    origin_id: &str,
) -> Result<(), StoreError> {
    if required_text_is_invalid(origin_id) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    transaction.execute(
        "INSERT INTO opaque_update_provenance
           (scope_id, stream_id, sequence, origin_id)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (scope_id, stream_id, sequence, origin_id) DO NOTHING",
        params![scope_id.as_str(), stream_id, to_i64(sequence, crate::StoreNumericField::SyncOpaqueUpdatesRecordOpaqueUpdateProvenanceInTransactionWriteSequence)?, origin_id],
    )?;
    Ok(())
}

pub(crate) fn validate_update_outbox_locator(
    update: &NewOpaqueUpdate,
    outbox_item: &NewSyncOutboxItem,
) -> Result<(), StoreError> {
    if !matches!(
        outbox_item.authorship.envelope().kind,
        facets_crypto::EnvelopeKind::Update | facets_crypto::EnvelopeKind::Snapshot
    ) || outbox_item.authorship.envelope().scope_id != update.scope_id
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}
