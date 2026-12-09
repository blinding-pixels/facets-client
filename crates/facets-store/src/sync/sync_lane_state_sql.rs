use facets_sync::SyncProtectionProfile;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::{
    from_i64, to_i64, update_sync_accepted_cursor_sequence_in_transaction, validate_device_id,
    validate_scope_id, validate_stream_id, ReceiptSettlement, StoreError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncLaneSenderState {
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub protection_profile: SyncProtectionProfile,
    pub generation_epoch: u64,
    pub author_device_id: String,
    pub highest_allocated_sequence: u64,
    pub confirmed_sequence: u64,
    pub confirmed_relay_sequence: Option<u64>,
    pub confirmed_body_identity: Option<String>,
    pub updated_at_unix_ms: u64,
}

impl SyncLaneSenderState {
    pub fn unresolved_count(&self) -> u64 {
        self.highest_allocated_sequence
            .saturating_sub(self.confirmed_sequence)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeReceiveFrontier {
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub epoch: u64,
    pub author_device_id: String,
    pub contiguous_sequence: u64,
    pub highest_observed_sequence: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeReceiveReceipt {
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub epoch: u64,
    pub author_device_id: String,
    pub lane_sequence: u64,
    pub relay_sequence: u64,
    pub body_identity: String,
    pub settlement: ReceiptSettlement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeReceiveCommitOutcome {
    Applied,
    ExactDuplicate,
    GapLimitExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSettlementProgress {
    ReceiptWritten,
    CursorAdvanced,
    Unchanged,
}

pub(crate) fn next_native_lane_sequence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
) -> Result<u64, StoreError> {
    next_lane_sequence_from_connection(
        connection,
        scope_id,
        lane_id,
        SyncProtectionProfile::OpenMlsPrivateMessage,
        epoch,
        author_device_id,
    )
}

pub(crate) fn next_document_lane_sequence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    author_device_id: &str,
) -> Result<u64, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    next_lane_sequence_from_connection(
        connection,
        scope_id,
        lane_id,
        SyncProtectionProfile::SpaceDocumentEpoch,
        0,
        author_device_id,
    )
}

fn next_lane_sequence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
) -> Result<u64, StoreError> {
    let sender = load_sync_lane_sender_state_from_connection(
        connection,
        scope_id,
        lane_id,
        protection_profile,
        generation_epoch,
        author_device_id,
    )?;
    if let (Some(window), Some(state)) = (
        facets_sync::SyncWireLane::of_profile(protection_profile).lane_sequence_window(),
        sender.as_ref(),
    ) {
        if state.unresolved_count() >= window.sender_run_ahead {
            return Err(StoreError::SyncLaneWindowExhausted);
        }
    }
    sender
        .map(|state| state.highest_allocated_sequence)
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncSyncLaneStateSqlNextLaneSequenceFromConnectionCheckRange, prior_cause: None })
}

pub(crate) fn reserve_document_lane_sequence_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    author_device_id: &str,
    lane_sequence: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    reserve_lane_ordinal_in_transaction(
        transaction,
        scope_id,
        lane_id,
        SyncProtectionProfile::SpaceDocumentEpoch,
        0,
        author_device_id,
        lane_sequence,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncSyncLaneStateSqlReserveDocumentLaneSequenceInTransactionCheckClock, prior_cause: None })?,
    )
}

pub(crate) fn reserve_lane_ordinal_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    validate_generation_epoch(protection_profile, generation_epoch)?;
    if now_unix_ms == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    ensure_lane_is_not_owned_by_membership_candidate(
        transaction,
        scope_id,
        lane_id,
        author_device_id,
    )?;
    let existing = load_sync_lane_sender_state_from_connection(
        transaction,
        scope_id,
        lane_id,
        protection_profile,
        generation_epoch,
        author_device_id,
    )?;
    let highest_allocated_sequence = existing
        .as_ref()
        .map(|state| state.highest_allocated_sequence)
        .unwrap_or(0);
    let confirmed_sequence = existing
        .as_ref()
        .map(|state| state.confirmed_sequence)
        .unwrap_or(0);
    if facets_sync::SyncWireLane::of_profile(protection_profile)
        .lane_sequence_window()
        .is_some_and(|window| {
            highest_allocated_sequence.saturating_sub(confirmed_sequence) >= window.sender_run_ahead
        })
    {
        return Err(StoreError::SyncLaneWindowExhausted);
    }
    let expected = highest_allocated_sequence
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSyncLaneStateSqlReserveLaneOrdinalInTransactionCheckHighestAllocatedSequence, prior_cause: None })?;
    if lane_sequence != expected {
        return Err(StoreError::SequenceConflict {
            expected: highest_allocated_sequence,
            actual: lane_sequence.saturating_sub(1),
        });
    }
    set_highest_allocated_lane_sequence(
        transaction,
        scope_id,
        lane_id,
        protection_profile,
        generation_epoch,
        author_device_id,
        lane_sequence,
        now_unix_ms,
    )
}

pub(crate) fn reserve_atomic_membership_native_lane_range_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequences: &[u64],
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_generation_epoch(SyncProtectionProfile::OpenMlsPrivateMessage, epoch)?;
    if lane_sequences.is_empty() || lane_sequences.contains(&0) || now_unix_ms == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    ensure_lane_is_not_owned_by_membership_candidate(
        transaction,
        scope_id,
        lane_id,
        author_device_id,
    )?;
    let existing = load_sync_lane_sender_state_from_connection(
        transaction,
        scope_id,
        lane_id,
        SyncProtectionProfile::OpenMlsPrivateMessage,
        epoch,
        author_device_id,
    )?;
    let highest_allocated_sequence = existing
        .as_ref()
        .map(|state| state.highest_allocated_sequence)
        .unwrap_or(0);
    let confirmed_sequence = existing
        .as_ref()
        .map(|state| state.confirmed_sequence)
        .unwrap_or(0);
    if highest_allocated_sequence != confirmed_sequence {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let mut expected = highest_allocated_sequence
        .checked_add(1)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncLaneStateSqlReserveAtomicMembershipNativeLaneRangeInTransactionCheckHighestAllocatedSequence, prior_cause: None })?;
    for lane_sequence in lane_sequences {
        if *lane_sequence != expected {
            return Err(StoreError::SequenceConflict {
                expected: expected.saturating_sub(1),
                actual: lane_sequence.saturating_sub(1),
            });
        }
        expected = expected.checked_add(1).ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncLaneStateSqlReserveAtomicMembershipNativeLaneRangeInTransactionCheckExpected, prior_cause: None })?;
    }
    set_highest_allocated_lane_sequence(
        transaction,
        scope_id,
        lane_id,
        SyncProtectionProfile::OpenMlsPrivateMessage,
        epoch,
        author_device_id,
        *lane_sequences.last().ok_or(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        })?,
        now_unix_ms,
    )
}

fn ensure_lane_is_not_owned_by_membership_candidate(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    author_device_id: &str,
) -> Result<(), StoreError> {
    if membership_candidate_owns_lane_in_transaction(
        transaction,
        scope_id,
        lane_id,
        author_device_id,
    )? {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    Ok(())
}

pub(crate) fn membership_candidate_owns_lane_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    author_device_id: &str,
) -> Result<bool, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    Ok(transaction.query_row(
        "SELECT EXISTS (
           SELECT 1
           FROM space_membership_reconciliation_candidates candidate
           JOIN space_membership_reconciliation_outbox job ON job.job_id = candidate.job_id
           WHERE job.status IN ('pending', 'publishing', 'failed-retryable')
             AND candidate.keying_scope_id = ?1
             AND candidate.keying_stream_id = ?2
             AND candidate.control_author_device_id = ?3
         )",
        params![scope_id.as_str(), lane_id, author_device_id],
        |row| row.get::<_, bool>(0),
    )?)
}

fn set_highest_allocated_lane_sequence(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO sync_lane_sender_state
            (scope_id, lane_id, protection_profile, generation_epoch, author_device_id,
             highest_allocated_sequence, confirmed_sequence,
             confirmed_relay_sequence, confirmed_body_identity, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, NULL, NULL, ?7)
         ON CONFLICT(scope_id, lane_id, protection_profile, generation_epoch, author_device_id)
         DO UPDATE SET
            highest_allocated_sequence = excluded.highest_allocated_sequence,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            scope_id.as_str(),
            lane_id,
            protection_profile.as_str(),
            to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlSetHighestAllocatedLaneSequenceWriteGenerationEpoch)?,
            author_device_id,
            to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlSetHighestAllocatedLaneSequenceWriteLaneSequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlSetHighestAllocatedLaneSequenceWriteNowUnixMs)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn rollback_unconfirmed_lane_reservation_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if lane_sequence == 0 || now_unix_ms == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let changed = if lane_sequence == 1 {
        transaction.execute(
            "DELETE FROM sync_lane_sender_state
             WHERE scope_id = ?1 AND lane_id = ?2 AND protection_profile = ?3
               AND generation_epoch = ?4 AND author_device_id = ?5
               AND highest_allocated_sequence = 1
               AND confirmed_sequence = 0",
            params![
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlRollbackUnconfirmedLaneReservationInTransactionWriteGenerationEpoch)?,
                author_device_id,
            ],
        )?
    } else {
        transaction.execute(
            "UPDATE sync_lane_sender_state
             SET highest_allocated_sequence = ?1, updated_at_unix_ms = ?2
             WHERE scope_id = ?3 AND lane_id = ?4 AND protection_profile = ?5
               AND generation_epoch = ?6 AND author_device_id = ?7
               AND highest_allocated_sequence = ?8 AND confirmed_sequence < ?8",
            params![
                to_i64(lane_sequence - 1, crate::StoreNumericField::SyncSyncLaneStateSqlRollbackUnconfirmedLaneReservationInTransactionWriteLaneSequence)?,
                to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlRollbackUnconfirmedLaneReservationInTransactionWriteNowUnixMs)?,
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlRollbackUnconfirmedLaneReservationInTransactionWriteGenerationEpochStep2)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlRollbackUnconfirmedLaneReservationInTransactionWriteLaneSequenceStep2)?,
            ],
        )?
    };
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn validate_reserved_lane_ordinal_for_reauthor_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let sender = load_sync_lane_sender_state_from_connection(
        transaction,
        scope_id,
        lane_id,
        protection_profile,
        generation_epoch,
        author_device_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if lane_sequence > sender.highest_allocated_sequence
        || lane_sequence <= sender.confirmed_sequence
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let receipt_exists = transaction
        .query_row(
            "SELECT 1
             FROM sync_lane_publication_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND protection_profile = ?3
               AND generation_epoch = ?4
               AND author_device_id = ?5
               AND lane_sequence = ?6",
            params![
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlValidateReservedLaneOrdinalForReauthorInTransactionWriteGenerationEpoch)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlValidateReservedLaneOrdinalForReauthorInTransactionWriteLaneSequence)?,
            ],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if receipt_exists {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn confirm_lane_publication_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
) -> Result<SyncLaneSenderState, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_body_identity(body_identity)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let mut sender = load_sync_lane_sender_state_from_connection(
        transaction,
        scope_id,
        lane_id,
        protection_profile,
        generation_epoch,
        author_device_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if lane_sequence > sender.highest_allocated_sequence {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionCheckClock, prior_cause: None })?;
    let existing = transaction
        .query_row(
            "SELECT relay_sequence, body_identity
             FROM sync_lane_publication_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND protection_profile = ?3
               AND generation_epoch = ?4
               AND author_device_id = ?5
               AND lane_sequence = ?6",
            params![
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteGenerationEpoch)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteLaneSequence)?,
            ],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    if let Some((existing_relay_sequence, existing_identity)) = existing {
        if from_i64(
            existing_relay_sequence,
            crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionReadExistingRelaySequence,
        )? != relay_sequence
            || existing_identity != body_identity
        {
            return Err(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct });
        }
    } else {
        transaction.execute(
            "INSERT INTO sync_lane_publication_receipts
                (scope_id, lane_id, protection_profile, generation_epoch, author_device_id,
                 lane_sequence, relay_sequence, body_identity, confirmed_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteGenerationEpochStep2)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteLaneSequenceStep2)?,
                to_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteRelaySequence)?,
                body_identity,
                to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlConfirmLanePublicationInTransactionWriteNowUnixMs)?,
            ],
        )?;
    }

    advance_sync_lane_sender_settlement_frontier_in_transaction(
        transaction,
        &mut sender,
        now_unix_ms,
    )?;
    Ok(sender)
}

pub(crate) fn advance_sync_lane_sender_settlement_frontier_in_transaction(
    transaction: &Transaction<'_>,
    sender: &mut SyncLaneSenderState,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    if now_unix_ms == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let candidate_reserves_lane = membership_candidate_owns_lane_in_transaction(
        transaction,
        &sender.scope_id,
        &sender.lane_id,
        &sender.author_device_id,
    )?;
    loop {
        let next_sequence = sender
            .confirmed_sequence
            .checked_add(1)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionCheckConfirmedSequence, prior_cause: None })?;
        let publication = transaction
            .query_row(
                "SELECT relay_sequence, body_identity
                 FROM sync_lane_publication_receipts
                 WHERE scope_id = ?1
                   AND lane_id = ?2
                   AND protection_profile = ?3
                   AND generation_epoch = ?4
                   AND author_device_id = ?5
                   AND lane_sequence = ?6",
                params![
                    sender.scope_id.as_str(),
                    &sender.lane_id,
                    sender.protection_profile.as_str(),
                    to_i64(sender.generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteGenerationEpoch)?,
                    &sender.author_device_id,
                    to_i64(next_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteNextSequence)?,
                ],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        if let Some((relay_sequence, identity)) = publication {
            sender.confirmed_sequence = next_sequence;
            sender.confirmed_relay_sequence = Some(from_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionReadRelaySequence)?);
            sender.confirmed_body_identity = Some(identity);
            continue;
        }
        if candidate_reserves_lane || next_sequence > sender.highest_allocated_sequence {
            break;
        }
        let discarded = transaction.query_row(
            "SELECT NOT EXISTS(
                 SELECT 1 FROM sync_outbox
                 WHERE scope_id = ?1 AND stream_id = ?2
                   AND protection_profile = ?3 AND author_device_id = ?4
                   AND (?3 = 'space-document-epoch' OR epoch = ?5)
                   AND lane_sequence = ?6
             )",
            params![
                sender.scope_id.as_str(),
                &sender.lane_id,
                sender.protection_profile.as_str(),
                &sender.author_device_id,
                to_i64(sender.generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteGenerationEpochStep2)?,
                to_i64(next_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteNextSequenceStep2)?,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if !discarded {
            break;
        }
        sender.confirmed_sequence = next_sequence;
    }
    sender.updated_at_unix_ms = now_unix_ms;
    transaction.execute(
        "UPDATE sync_lane_sender_state
         SET confirmed_sequence = ?1,
             confirmed_relay_sequence = ?2,
             confirmed_body_identity = ?3,
             updated_at_unix_ms = ?4
         WHERE scope_id = ?5
           AND lane_id = ?6
           AND protection_profile = ?7
           AND generation_epoch = ?8
           AND author_device_id = ?9",
        params![
            to_i64(sender.confirmed_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteSenderConfirmedSequence)?,
            sender.confirmed_relay_sequence.map(|value| to_i64(value, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteValue)).transpose()?,
            &sender.confirmed_body_identity,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteNowUnixMs)?,
            sender.scope_id.as_str(),
            &sender.lane_id,
            sender.protection_profile.as_str(),
            to_i64(sender.generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceSyncLaneSenderSettlementFrontierInTransactionWriteGenerationEpochStep3)?,
            &sender.author_device_id,
        ],
    )?;
    Ok(())
}

pub(crate) fn delete_sync_lane_sender_state_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_lane_sender_state WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn load_sync_lane_sender_state_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
    author_device_id: &str,
) -> Result<Option<SyncLaneSenderState>, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_generation_epoch(protection_profile, generation_epoch)?;
    connection
        .query_row(
            "SELECT highest_allocated_sequence, confirmed_sequence,
                    confirmed_relay_sequence, confirmed_body_identity,
                    updated_at_unix_ms
             FROM sync_lane_sender_state
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND protection_profile = ?3
               AND generation_epoch = ?4
               AND author_device_id = ?5",
            params![
                scope_id.as_str(),
                lane_id,
                protection_profile.as_str(),
                to_i64(generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlLoadSyncLaneSenderStateFromConnectionWriteGenerationEpoch)?,
                author_device_id,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(
                highest_allocated_sequence,
                confirmed_sequence,
                confirmed_relay_sequence,
                confirmed_body_identity,
                updated_at_unix_ms,
            )| {
                Ok(SyncLaneSenderState {
                    scope_id: scope_id.clone(),
                    lane_id: lane_id.to_string(),
                    protection_profile,
                    generation_epoch,
                    author_device_id: author_device_id.to_string(),
                    highest_allocated_sequence: from_i64(highest_allocated_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlLoadSyncLaneSenderStateFromConnectionReadHighestAllocatedSequence)?,
                    confirmed_sequence: from_i64(confirmed_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlLoadSyncLaneSenderStateFromConnectionReadConfirmedSequence)?,
                    confirmed_relay_sequence: confirmed_relay_sequence.map(|value| from_i64(value, crate::StoreNumericField::SyncSyncLaneStateSqlLoadSyncLaneSenderStateFromConnectionReadValue)).transpose()?,
                    confirmed_body_identity,
                    updated_at_unix_ms: from_i64(updated_at_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlLoadSyncLaneSenderStateFromConnectionReadUpdatedAtUnixMs)?,
                })
            },
        )
        .transpose()
}

pub(crate) fn load_native_receive_frontier_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
) -> Result<Option<NativeReceiveFrontier>, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    connection
        .query_row(
            "SELECT contiguous_sequence, highest_observed_sequence, updated_at_unix_ms
             FROM sync_native_receive_frontiers
             WHERE scope_id = ?1 AND lane_id = ?2 AND epoch = ?3
               AND author_device_id = ?4",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(
                    epoch,
                    crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveFrontierFromConnectionWriteEpoch
                )?,
                author_device_id
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
        .map(
            |(contiguous_sequence, highest_observed_sequence, updated_at_unix_ms)| {
                native_receive_frontier_from_stored_values(
                    scope_id,
                    lane_id,
                    epoch,
                    author_device_id,
                    contiguous_sequence,
                    highest_observed_sequence,
                    updated_at_unix_ms,
                )
            },
        )
        .transpose()
}

pub(crate) fn list_native_receive_lane_frontiers_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
) -> Result<Vec<NativeReceiveFrontier>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    let mut statement = connection.prepare(
        "SELECT author_device_id, contiguous_sequence, highest_observed_sequence,
                updated_at_unix_ms
         FROM sync_native_receive_frontiers
         WHERE scope_id = ?1 AND lane_id = ?2 AND epoch = ?3
         ORDER BY author_device_id",
    )?;
    let frontiers = statement
        .query_map(
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(
                    epoch,
                    crate::StoreNumericField::SyncSyncLaneStateSqlListNativeReceiveLaneFrontiersFromConnectionWriteEpoch
                )?
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )?
        .map(|row| {
            let (
                author_device_id,
                contiguous_sequence,
                highest_observed_sequence,
                updated_at_unix_ms,
            ) = row?;
            native_receive_frontier_from_stored_values(
                scope_id,
                lane_id,
                epoch,
                &author_device_id,
                contiguous_sequence,
                highest_observed_sequence,
                updated_at_unix_ms,
            )
        })
        .collect();
    frontiers
}

fn native_receive_frontier_from_stored_values(
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    contiguous_sequence: i64,
    highest_observed_sequence: i64,
    updated_at_unix_ms: i64,
) -> Result<NativeReceiveFrontier, StoreError> {
    validate_device_id(author_device_id)?;
    Ok(NativeReceiveFrontier {
        scope_id: scope_id.clone(),
        lane_id: lane_id.to_string(),
        epoch,
        author_device_id: author_device_id.to_string(),
        contiguous_sequence: from_i64(contiguous_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlNativeReceiveFrontierFromStoredValuesReadContiguousSequence)?,
        highest_observed_sequence: from_i64(highest_observed_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlNativeReceiveFrontierFromStoredValuesReadHighestObservedSequence)?,
        updated_at_unix_ms: from_i64(updated_at_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlNativeReceiveFrontierFromStoredValuesReadUpdatedAtUnixMs)?,
    })
}

pub(crate) fn record_authenticated_native_lane_observations_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    observations: &[(String, u64)],
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncLaneStateSqlRecordAuthenticatedNativeLaneObservationsToConnectionCheckClock, prior_cause: None })?;
    for (author_device_id, lane_sequence) in observations {
        validate_device_id(author_device_id)?;
        if *lane_sequence == 0 {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        transaction.execute(
            "INSERT INTO sync_native_receive_frontiers
                (scope_id, lane_id, epoch, author_device_id, contiguous_sequence,
                 highest_observed_sequence, updated_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)
             ON CONFLICT(scope_id, lane_id, epoch, author_device_id)
             DO UPDATE SET
                highest_observed_sequence = MAX(
                    sync_native_receive_frontiers.highest_observed_sequence,
                    excluded.highest_observed_sequence
                ),
                updated_at_unix_ms = excluded.updated_at_unix_ms",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlRecordAuthenticatedNativeLaneObservationsToConnectionWriteEpoch)?,
                author_device_id,
                to_i64(*lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlRecordAuthenticatedNativeLaneObservationsToConnectionWriteLaneSequence)?,
                to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlRecordAuthenticatedNativeLaneObservationsToConnectionWriteNowUnixMs)?,
            ],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn load_native_receive_receipt_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
) -> Result<Option<NativeReceiveReceipt>, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    connection
        .query_row(
            "SELECT relay_sequence, body_identity, settlement_kind
             FROM sync_native_receive_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND epoch = ?3
               AND author_device_id = ?4
               AND lane_sequence = ?5",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveReceiptFromConnectionWriteEpoch)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveReceiptFromConnectionWriteLaneSequence)?,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?
        .map(|(relay_sequence, body_identity, settlement)| {
            Ok(NativeReceiveReceipt {
                scope_id: scope_id.clone(),
                lane_id: lane_id.to_string(),
                epoch,
                author_device_id: author_device_id.to_string(),
                lane_sequence,
                relay_sequence: from_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveReceiptFromConnectionReadRelaySequence)?,
                body_identity,
                settlement: ReceiptSettlement::from_str(&settlement)?,
            })
        })
        .transpose()
}

pub(crate) fn max_native_lane_durable_evidence_relay_sequence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
) -> Result<Option<u64>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    connection
        .query_row(
            "SELECT MAX(relay_sequence) FROM (
                 SELECT relay_sequence
                 FROM sync_native_receive_receipts
                 WHERE scope_id = ?1 AND lane_id = ?2
                 UNION ALL
                 SELECT relay_sequence
                 FROM sync_lane_publication_receipts
                 WHERE scope_id = ?1
                   AND lane_id = ?2
                   AND protection_profile = 'openmls-private-message'
             )",
            params![scope_id.as_str(), lane_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .map(|value| from_i64(value, crate::StoreNumericField::SyncSyncLaneStateSqlMaxNativeLaneDurableEvidenceRelaySequenceFromConnectionReadValue))
        .transpose()
}

pub(crate) fn commit_native_receive_frontier_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
) -> Result<NativeReceiveCommitOutcome, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_body_identity(body_identity)?;
    if lane_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let current = load_native_receive_frontier_from_connection(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
    )?
    .map(|frontier| frontier.contiguous_sequence)
    .unwrap_or(0);
    let receipted_body_identity = transaction
        .query_row(
            "SELECT body_identity
             FROM sync_native_receive_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND epoch = ?3
               AND author_device_id = ?4
               AND lane_sequence = ?5",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlCommitNativeReceiveFrontierInTransactionWriteEpoch)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlCommitNativeReceiveFrontierInTransactionWriteLaneSequence)?,
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    if let Some(receipted_body_identity) = receipted_body_identity {
        if receipted_body_identity == body_identity {
            return Ok(NativeReceiveCommitOutcome::ExactDuplicate);
        }
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if lane_sequence <= current {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if lane_sequence.saturating_sub(current)
        > facets_sync::SyncWireLane::MLS_LANE_SEQUENCE_WINDOW.receiver_open_ahead
    {
        return Ok(NativeReceiveCommitOutcome::GapLimitExceeded);
    }

    insert_native_receive_frontier_and_receipt_in_transaction(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
        lane_sequence,
        relay_sequence,
        body_identity,
        ReceiptSettlement::Applied,
    )?;
    Ok(NativeReceiveCommitOutcome::Applied)
}

pub(crate) fn seed_joiner_native_receive_lane_baseline_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    contiguous_sequence: u64,
) -> Result<(), StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    if contiguous_sequence == 0 {
        return Err(StoreError::JoinerBaselineCoverageInvalid);
    }
    if load_native_receive_frontier_from_connection(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
    )?
    .is_some()
    {
        return Err(StoreError::JoinerBaselineCoverageInvalid);
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncLaneStateSqlSeedJoinerNativeReceiveLaneBaselineInTransactionCheckClock, prior_cause: None })?;
    transaction.execute(
        "INSERT INTO sync_native_receive_frontiers
            (scope_id, lane_id, epoch, author_device_id, contiguous_sequence,
             highest_observed_sequence, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlSeedJoinerNativeReceiveLaneBaselineInTransactionWriteEpoch)?,
            author_device_id,
            to_i64(contiguous_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlSeedJoinerNativeReceiveLaneBaselineInTransactionWriteContiguousSequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlSeedJoinerNativeReceiveLaneBaselineInTransactionWriteNowUnixMs)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn commit_refused_native_receive_receipt_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
) -> Result<bool, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_body_identity(body_identity)?;
    if lane_sequence == 0 || relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let current = load_native_receive_frontier_from_connection(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
    )?
    .map(|frontier| frontier.contiguous_sequence)
    .unwrap_or(0);
    if lane_sequence <= current
        || load_native_receive_receipt_from_connection(
            transaction,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
            lane_sequence,
        )?
        .is_some()
    {
        return Ok(false);
    }
    if lane_sequence - current
        > facets_sync::SyncWireLane::MLS_LANE_SEQUENCE_WINDOW.receiver_open_ahead
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    insert_native_receive_frontier_and_receipt_in_transaction(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
        lane_sequence,
        relay_sequence,
        body_identity,
        ReceiptSettlement::Refused,
    )?;
    Ok(true)
}

pub(crate) fn commit_joiner_native_receive_frontier_baseline_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
) -> Result<NativeReceiveCommitOutcome, StoreError> {
    validate_lane_identity(scope_id, lane_id, author_device_id)?;
    validate_body_identity(body_identity)?;
    if lane_sequence == 0 || relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if load_native_receive_frontier_from_connection(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
    )?
    .is_some()
    {
        return commit_native_receive_frontier_in_transaction(
            transaction,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
            lane_sequence,
            relay_sequence,
            body_identity,
        );
    }
    insert_native_receive_frontier_and_receipt_in_transaction(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
        lane_sequence,
        relay_sequence,
        body_identity,
        ReceiptSettlement::Applied,
    )?;
    Ok(NativeReceiveCommitOutcome::Applied)
}

fn insert_native_receive_frontier_and_receipt_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
    settlement: ReceiptSettlement,
) -> Result<(), StoreError> {
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionCheckClock, prior_cause: None })?;
    transaction.execute(
        "INSERT INTO sync_native_receive_frontiers
            (scope_id, lane_id, epoch, author_device_id, contiguous_sequence,
             highest_observed_sequence, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)
         ON CONFLICT(scope_id, lane_id, epoch, author_device_id)
         DO UPDATE SET
            highest_observed_sequence = MAX(
                sync_native_receive_frontiers.highest_observed_sequence,
                excluded.highest_observed_sequence
            ),
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteEpoch)?,
            author_device_id,
            to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteLaneSequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteNowUnixMs)?,
        ],
    )?;
    transaction.execute(
        "INSERT INTO sync_native_receive_receipts
            (scope_id, lane_id, epoch, author_device_id, lane_sequence,
             body_identity, relay_sequence, applied_at_unix_ms, settlement_kind)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteEpochStep2)?,
            author_device_id,
            to_i64(lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteLaneSequenceStep2)?,
            body_identity,
            to_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteRelaySequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlInsertNativeReceiveFrontierAndReceiptInTransactionWriteNowUnixMsStep2)?,
            settlement.as_str(),
        ],
    )?;
    advance_native_receive_frontier_in_transaction(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
        now_unix_ms,
    )?;
    Ok(())
}

fn advance_native_receive_frontier_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
    author_device_id: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    let mut contiguous = load_native_receive_frontier_from_connection(
        transaction,
        scope_id,
        lane_id,
        epoch,
        author_device_id,
    )?
    .map(|frontier| frontier.contiguous_sequence)
    .unwrap_or(0);
    loop {
        let next = contiguous.checked_add(1).ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionCheckContiguous, prior_cause: None })?;
        let exists = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sync_native_receive_receipts
                 WHERE scope_id = ?1 AND lane_id = ?2 AND epoch = ?3
                   AND author_device_id = ?4 AND lane_sequence = ?5
             )",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(
                    epoch,
                    crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionWriteEpoch
                )?,
                author_device_id,
                to_i64(
                    next,
                    crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionWriteNext
                )?
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if !exists {
            break;
        }
        contiguous = next;
    }
    transaction.execute(
        "UPDATE sync_native_receive_frontiers
         SET contiguous_sequence = ?1, updated_at_unix_ms = ?2
         WHERE scope_id = ?3 AND lane_id = ?4 AND epoch = ?5
           AND author_device_id = ?6",
        params![
            to_i64(contiguous, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionWriteContiguous)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionWriteNowUnixMs)?,
            scope_id.as_str(),
            lane_id,
            to_i64(epoch, crate::StoreNumericField::SyncSyncLaneStateSqlAdvanceNativeReceiveFrontierInTransactionWriteEpochStep2)?,
            author_device_id,
        ],
    )?;
    Ok(())
}

pub(crate) fn commit_refused_native_receive_receipt_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    authority_epoch: u64,
    message_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
    safe_cursor_sequence: Option<u64>,
) -> Result<NativeSettlementProgress, StoreError> {
    if authority_epoch == 0
        || safe_cursor_sequence == Some(0)
        || safe_cursor_sequence.is_some_and(|cursor| cursor > relay_sequence)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let receipted = commit_refused_native_receive_receipt_in_transaction(
        &transaction,
        scope_id,
        lane_id,
        message_epoch,
        author_device_id,
        lane_sequence,
        relay_sequence,
        body_identity,
    )?;
    let mut cursor_advanced = false;
    if let Some(cursor_sequence) = safe_cursor_sequence {
        cursor_advanced = update_sync_accepted_cursor_sequence_in_transaction(
            &transaction,
            scope_id,
            lane_id,
            authority_epoch,
            cursor_sequence,
        )?;
    }
    transaction.commit()?;
    Ok(if receipted {
        NativeSettlementProgress::ReceiptWritten
    } else if cursor_advanced {
        NativeSettlementProgress::CursorAdvanced
    } else {
        NativeSettlementProgress::Unchanged
    })
}

pub(crate) fn commit_exact_native_receive_cursor_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    authority_epoch: u64,
    message_epoch: u64,
    author_device_id: &str,
    lane_sequence: u64,
    relay_sequence: u64,
    body_identity: &str,
    safe_cursor_sequence: Option<u64>,
) -> Result<NativeSettlementProgress, StoreError> {
    if authority_epoch == 0
        || safe_cursor_sequence == Some(0)
        || safe_cursor_sequence.is_some_and(|cursor| cursor > relay_sequence)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if commit_native_receive_frontier_in_transaction(
        &transaction,
        scope_id,
        lane_id,
        message_epoch,
        author_device_id,
        lane_sequence,
        relay_sequence,
        body_identity,
    )? != NativeReceiveCommitOutcome::ExactDuplicate
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let mut cursor_advanced = false;
    if let Some(cursor_sequence) = safe_cursor_sequence {
        cursor_advanced = update_sync_accepted_cursor_sequence_in_transaction(
            &transaction,
            scope_id,
            lane_id,
            authority_epoch,
            cursor_sequence,
        )?;
    }
    transaction.commit()?;
    Ok(if cursor_advanced {
        NativeSettlementProgress::CursorAdvanced
    } else {
        NativeSettlementProgress::Unchanged
    })
}

fn validate_lane_identity(
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    author_device_id: &str,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    validate_device_id(author_device_id)
}

fn validate_generation_epoch(
    protection_profile: SyncProtectionProfile,
    generation_epoch: u64,
) -> Result<(), StoreError> {
    match (protection_profile, generation_epoch) {
        (SyncProtectionProfile::OpenMlsPrivateMessage, 1..)
        | (SyncProtectionProfile::SpaceDocumentEpoch, 0) => Ok(()),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

pub(crate) fn validate_body_identity(body_identity: &str) -> Result<(), StoreError> {
    if facets_crypto::Sha256Hex::parse(body_identity).is_ok() {
        Ok(())
    } else {
        Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        })
    }
}

pub(crate) fn settle_unconfirmed_lane_debt_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    transaction.execute(
        "UPDATE sync_lane_sender_state
         SET confirmed_sequence = highest_allocated_sequence,
             updated_at_unix_ms = ?2
         WHERE scope_id = ?1
           AND confirmed_sequence < highest_allocated_sequence",
        params![
            scope_id.as_str(),
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncLaneStateSqlSettleUnconfirmedLaneDebtForScopeInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncSyncLaneStateSqlSettleUnconfirmedLaneDebtForScopeInTransactionWriteValue)?
        ],
    )?;
    Ok(())
}

pub(crate) fn load_native_receive_epoch_at_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    relay_sequence: u64,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT epoch FROM sync_native_receive_receipts
             WHERE scope_id = ?1 AND lane_id = ?2 AND relay_sequence <= ?3
             ORDER BY relay_sequence DESC LIMIT 1",
            params![
                scope_id.as_str(),
                lane_id,
                to_i64(
                    relay_sequence,
                    crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveEpochAtFromConnectionWriteRelaySequence
                )?
            ],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncLaneStateSqlLoadNativeReceiveEpochAtFromConnectionReadValue,
            )
        })
        .transpose()
}

pub(crate) fn own_publications_fill_relay_range_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    after_relay_sequence: u64,
    through_relay_sequence: u64,
) -> Result<bool, StoreError> {
    if through_relay_sequence <= after_relay_sequence {
        return Ok(true);
    }
    let own_rows = connection.query_row(
        "SELECT COUNT(*) FROM sync_lane_publication_receipts
         WHERE scope_id = ?1 AND lane_id = ?2
           AND relay_sequence > ?3 AND relay_sequence <= ?4",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(after_relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlOwnPublicationsFillRelayRangeFromConnectionWriteAfterRelaySequence)?,
            to_i64(through_relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlOwnPublicationsFillRelayRangeFromConnectionWriteThroughRelaySequence)?,
        ],
        |row| row.get::<_, i64>(0),
    )?;
    Ok(from_i64(
        own_rows,
        crate::StoreNumericField::SyncSyncLaneStateSqlOwnPublicationsFillRelayRangeFromConnectionReadOwnRows,
    )? == through_relay_sequence - after_relay_sequence)
}

pub struct OwnNativePublication<'a> {
    pub scope_id: &'a facets_sync::ScopeId,
    pub lane_id: &'a str,
    pub generation_epoch: u64,
    pub author_device_id: &'a str,
    pub lane_sequence: u64,
    pub relay_sequence: u64,
    pub body_identity: &'a str,
}

pub(crate) fn own_native_publication_confirmed_from_connection(
    connection: &Connection,
    publication: &OwnNativePublication<'_>,
) -> Result<bool, StoreError> {
    validate_scope_id(publication.scope_id)?;
    Ok(connection.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM sync_lane_publication_receipts
           WHERE scope_id = ?1 AND lane_id = ?2 AND protection_profile = ?3
             AND generation_epoch = ?4 AND author_device_id = ?5
             AND lane_sequence = ?6 AND relay_sequence = ?7 AND body_identity = ?8
         )",
        params![
            publication.scope_id.as_str(),
            publication.lane_id,
            SyncProtectionProfile::OpenMlsPrivateMessage.as_str(),
            to_i64(publication.generation_epoch, crate::StoreNumericField::SyncSyncLaneStateSqlOwnNativePublicationConfirmedFromConnectionWriteGenerationEpoch)?,
            publication.author_device_id,
            to_i64(publication.lane_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlOwnNativePublicationConfirmedFromConnectionWriteLaneSequence)?,
            to_i64(publication.relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlOwnNativePublicationConfirmedFromConnectionWriteRelaySequence)?,
            publication.body_identity,
        ],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn bind_replayed_own_native_receipt_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    relay_sequence: u64,
    local_update_sequence: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_native_receive_receipts
         SET opaque_update_sequence = ?4
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND relay_sequence = ?3
           AND opaque_update_sequence IS NULL
           AND NOT EXISTS (
             SELECT 1
             FROM sync_native_receive_receipts bound
             WHERE bound.scope_id = ?1
               AND bound.lane_id = ?2
               AND bound.opaque_update_sequence = ?4
           )",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlBindReplayedOwnNativeReceiptInTransactionWriteRelaySequence)?,
            to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlBindReplayedOwnNativeReceiptInTransactionWriteLocalUpdateSequence)?
        ],
    )?;
    Ok(())
}

pub(crate) struct HeldNativeBinding {
    pub(crate) row_id: i64,
    pub(crate) project_id: String,
    pub(crate) covered: bool,
    pub(crate) binding: crate::NewSurfaceBinding,
    pub(crate) update: crate::NewOpaqueUpdate,
}

pub(crate) fn load_held_native_bindings_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    covered_through: Option<u64>,
) -> Result<Vec<HeldNativeBinding>, StoreError> {
    let covered_through = covered_through
        .map(|covered| to_i64(covered, crate::StoreNumericField::SyncSyncLaneStateSqlLoadHeldNativeBindingsInTransactionWriteCoveredThrough))
        .transpose()?;
    let held = transaction
        .prepare(
            "SELECT rowid, held_project_id, held_binding_key, held_binding_stream_id,
                    held_binding_display_id, held_update_bytes, held_update_origin_id,
                    relay_sequence <= ?3
             FROM sync_native_receive_receipts
             WHERE scope_id = ?1 AND lane_id = ?2 AND settlement_kind = 'held'
             ORDER BY relay_sequence",
        )?
        .query_map(
            params![scope_id.as_str(), lane_id, covered_through],
            |row| {
                Ok(HeldNativeBinding {
                    row_id: row.get(0)?,
                    project_id: row.get(1)?,
                    covered: row.get::<_, Option<bool>>(7)?.unwrap_or(false),
                    binding: crate::NewSurfaceBinding {
                        scope_id: scope_id.clone(),
                        binding_key: row.get(2)?,
                        stream_id: row.get(3)?,
                        display_id: row.get(4)?,
                    },
                    update: crate::NewOpaqueUpdate {
                        scope_id: scope_id.clone(),
                        stream_id: lane_id.to_string(),
                        expected_after_sequence: None,
                        update_bytes: row.get(5)?,
                        origin_id: row.get(6)?,
                    },
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(held)
}

pub(crate) fn settle_held_native_binding_in_transaction(
    transaction: &Transaction<'_>,
    row_id: i64,
    settlement: ReceiptSettlement,
    opaque_update_sequence: Option<u64>,
) -> Result<(), StoreError> {
    let opaque_update_sequence = opaque_update_sequence
        .map(|sequence| to_i64(sequence, crate::StoreNumericField::SyncSyncLaneStateSqlSettleHeldNativeBindingInTransactionWriteOpaqueUpdateSequence))
        .transpose()?;
    let changed = transaction.execute(
        "UPDATE sync_native_receive_receipts
         SET settlement_kind = ?2,
             opaque_update_sequence = ?3,
             held_project_id = NULL,
             held_binding_key = NULL,
             held_binding_stream_id = NULL,
             held_binding_display_id = NULL,
             held_update_bytes = NULL,
             held_update_origin_id = NULL
         WHERE rowid = ?1 AND settlement_kind = 'held'",
        params![row_id, settlement.as_str(), opaque_update_sequence],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn cancel_held_native_bindings_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    binding_key: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_native_receive_receipts
         SET settlement_kind = 'applied',
             held_project_id = NULL,
             held_binding_key = NULL,
             held_binding_stream_id = NULL,
             held_binding_display_id = NULL,
             held_update_bytes = NULL,
             held_update_origin_id = NULL
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND held_binding_key = ?3
           AND settlement_kind = 'held'",
        params![scope_id.as_str(), lane_id, binding_key],
    )?;
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "each argument is one coordinate of the received row or one field of the binding it parks"
)]
pub(crate) fn hold_native_receive_receipt_for_project_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &str,
    lane_id: &str,
    relay_sequence: u64,
    author_device_id: &str,
    body_identity: &str,
    project_id: &str,
    binding: &crate::NewSurfaceBinding,
    update: &crate::NewOpaqueUpdate,
) -> Result<(), StoreError> {
    let changed = transaction.execute(
        "UPDATE sync_native_receive_receipts
         SET settlement_kind = 'held',
             held_project_id = ?1,
             held_binding_key = ?2,
             held_binding_stream_id = ?3,
             held_binding_display_id = ?4,
             held_update_bytes = ?5,
             held_update_origin_id = ?6
         WHERE scope_id = ?7
           AND lane_id = ?8
           AND relay_sequence = ?9
           AND author_device_id = ?10
           AND body_identity = ?11
           AND settlement_kind = 'applied'
           AND opaque_update_sequence IS NULL",
        params![
            project_id,
            &binding.binding_key,
            &binding.stream_id,
            &binding.display_id,
            &update.update_bytes,
            update.origin_id.as_deref(),
            scope_id,
            lane_id,
            to_i64(relay_sequence, crate::StoreNumericField::SyncSyncLaneStateSqlHoldNativeReceiveReceiptForProjectInTransactionWriteRelaySequence)?,
            author_device_id,
            body_identity,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn record_sync_lane_exchange_failure_in_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    report: facets_sync::AttemptReport,
    relay_retry_after_ms: Option<u64>,
    now_unix_ms: u64,
) -> Result<Option<u64>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    let transaction = connection.transaction()?;
    let attempt_count = transaction
        .query_row(
            "SELECT attempt_count FROM sync_lane_exchange_attempts
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|count| {
            from_i64(
                count,
                crate::StoreNumericField::SyncSyncLaneStateSqlLaneExchangeAttemptReadCount,
            )
        })
        .transpose()?
        .unwrap_or(0);
    let next_attempt_unix_ms = facets_sync::settle_attempt_after_relay_delay(
        report,
        attempt_count,
        now_unix_ms,
        relay_retry_after_ms,
    )
    .and_then(|settlement| settlement.next_attempt_unix_ms);
    match next_attempt_unix_ms {
        Some(next_attempt_unix_ms) => {
            let write = |value: u64| {
                to_i64(
                    value,
                    crate::StoreNumericField::SyncSyncLaneStateSqlLaneExchangeAttemptWrite,
                )
            };
            transaction.execute(
                "INSERT INTO sync_lane_exchange_attempts
                   (scope_id, stream_id, attempt_count, next_attempt_unix_ms)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (scope_id, stream_id) DO UPDATE SET
                   attempt_count = excluded.attempt_count,
                   next_attempt_unix_ms = excluded.next_attempt_unix_ms",
                params![
                    scope_id.as_str(),
                    stream_id,
                    write(attempt_count.saturating_add(1))?,
                    write(next_attempt_unix_ms)?,
                ],
            )?;
        }
        None => {
            transaction.execute(
                "DELETE FROM sync_lane_exchange_attempts WHERE scope_id = ?1 AND stream_id = ?2",
                params![scope_id.as_str(), stream_id],
            )?;
        }
    }
    transaction.commit()?;
    Ok(next_attempt_unix_ms)
}

pub(crate) fn clear_sync_lane_exchange_attempts_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: Option<&str>,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    if let Some(stream_id) = stream_id {
        validate_stream_id(stream_id)?;
    }
    connection.execute(
        "DELETE FROM sync_lane_exchange_attempts
         WHERE scope_id = ?1 AND (?2 IS NULL OR stream_id = ?2)",
        params![scope_id.as_str(), stream_id],
    )?;
    Ok(())
}

pub(crate) fn load_sync_lane_next_exchange_attempt_unix_ms_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    connection
        .query_row(
            "SELECT next_attempt_unix_ms FROM sync_lane_exchange_attempts
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncLaneStateSqlLaneExchangeAttemptReadNext,
            )
        })
        .transpose()
}
