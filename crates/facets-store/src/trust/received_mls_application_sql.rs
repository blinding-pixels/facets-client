use crate::validation::required_text_is_invalid;
use rusqlite::{params, OptionalExtension, Transaction};

use crate::{
    commit_joiner_native_receive_frontier_baseline_in_transaction,
    commit_native_receive_frontier_in_transaction, from_i64,
    seed_joiner_native_receive_lane_baseline_in_transaction, to_i64,
    update_sync_accepted_cursor_sequence_in_transaction, NativeReceiveCommitOutcome,
    NativeReceiveCoordinates, ReceivedMlsApplicationOutcome, ReceivedMlsApplicationState,
    StoreError,
};

pub(crate) fn prepare_received_mls_application_in_transaction(
    transaction: &Transaction<'_>,
    state: &ReceivedMlsApplicationState,
) -> Result<Option<ReceivedMlsApplicationOutcome>, StoreError> {
    validate_received_mls_application_state(state)?;
    crate::reject_admission_to_closed_space(
        transaction,
        None,
        Some(&facets_sync::ScopeId::from(
            state.expected_epoch.scope_id.as_str(),
        )),
    )?;

    if state.native_receive.is_none() {
        let accepted_cursor = transaction
            .query_row(
                r#"
                SELECT accepted_cursor_sequence
                FROM sync_stream_authority
                WHERE scope_id = ?1 AND stream_id = ?2 AND accepted_epoch = ?3
                "#,
                params![
                    &state.expected_epoch.scope_id,
                    &state.expected_epoch.stream_id,
                    to_i64(state.authority_epoch, crate::StoreNumericField::TrustReceivedMlsApplicationSqlPrepareReceivedMlsApplicationInTransactionWriteStateAuthorityEpoch)?,
                ],
                |row| row.get::<_, Option<i64>>(0),
            )
            .optional()?
            .flatten()
            .map(|value| from_i64(value, crate::StoreNumericField::TrustReceivedMlsApplicationSqlPrepareReceivedMlsApplicationInTransactionReadValue))
            .transpose()?;
        if accepted_cursor.is_some_and(|cursor| cursor >= state.relay_sequence) {
            return Ok(Some(ReceivedMlsApplicationOutcome::CursorAdvanced));
        }
    }

    let state_changed = transaction.execute(
        r#"
        UPDATE sync_mls_group_epochs
        SET serialized_group_state = ?1
        WHERE scope_id = ?2
          AND epoch = ?3
          AND serialized_group_state = ?4
        "#,
        params![
            &state.updated_epoch.serialized_group_state[..],
            &state.expected_epoch.scope_id,
            to_i64(state.expected_epoch.epoch, crate::StoreNumericField::TrustReceivedMlsApplicationSqlPrepareReceivedMlsApplicationInTransactionWriteStateExpectedEpochEpoch)?,
            &state.expected_epoch.serialized_group_state[..],
        ],
    )?;
    if state_changed != 1 {
        let persisted_group_state = transaction
            .query_row(
                r#"
                SELECT serialized_group_state
                FROM sync_mls_group_epochs
                WHERE scope_id = ?1 AND epoch = ?2
                "#,
                params![
                    &state.expected_epoch.scope_id,
                    to_i64(state.expected_epoch.epoch, crate::StoreNumericField::TrustReceivedMlsApplicationSqlPrepareReceivedMlsApplicationInTransactionWriteStateExpectedEpochEpochStep2)?,
                ],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        let Some(persisted_group_state) = persisted_group_state else {
            return Err(StoreError::InvalidKeyingState);
        };
        if state.native_receive.is_some()
            && persisted_group_state == *state.updated_epoch.serialized_group_state
        {
            finish_received_mls_application_coordinates_in_transaction(
                transaction,
                &facets_sync::ScopeId::from(state.expected_epoch.scope_id.as_str()),
                &state.expected_epoch.stream_id,
                state.authority_epoch,
                state.relay_sequence,
                state.native_receive.as_ref(),
            )?;
        }
        return Ok(Some(ReceivedMlsApplicationOutcome::GroupStateAdvanced));
    }

    Ok(None)
}

pub(crate) fn finish_received_mls_joiner_application_coordinates_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    authority_epoch: u64,
    relay_sequence: u64,
    native_receive: Option<&NativeReceiveCoordinates>,
    joiner_lane_baselines: &[crate::NativeReceiveLaneBaseline],
) -> Result<(), StoreError> {
    crate::pin_native_lane_join_position_in_transaction(
        transaction,
        scope_id,
        stream_id,
        relay_sequence.saturating_sub(1),
    )?;
    for baseline in joiner_lane_baselines {
        seed_joiner_native_receive_lane_baseline_in_transaction(
            transaction,
            scope_id,
            stream_id,
            authority_epoch,
            &baseline.author_device_id,
            baseline.contiguous_sequence,
        )?;
    }
    let cursor_sequence = if let Some(native_receive) = native_receive {
        match commit_joiner_native_receive_frontier_baseline_in_transaction(
            transaction,
            scope_id,
            stream_id,
            native_receive.epoch,
            &native_receive.author_device_id,
            native_receive.lane_sequence,
            relay_sequence,
            &native_receive.body_identity,
        )? {
            NativeReceiveCommitOutcome::Applied | NativeReceiveCommitOutcome::ExactDuplicate => {}
            NativeReceiveCommitOutcome::GapLimitExceeded => {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
        }
        native_receive.safe_cursor_sequence
    } else {
        Some(relay_sequence)
    };
    if let Some(cursor_sequence) = cursor_sequence {
        update_sync_accepted_cursor_sequence_in_transaction(
            transaction,
            scope_id,
            stream_id,
            authority_epoch,
            cursor_sequence,
        )?;
    }
    Ok(())
}

pub(crate) fn finish_received_mls_application_in_transaction(
    transaction: &Transaction<'_>,
    state: &ReceivedMlsApplicationState,
) -> Result<(), StoreError> {
    finish_received_mls_application_coordinates_in_transaction(
        transaction,
        &facets_sync::ScopeId::from(state.expected_epoch.scope_id.as_str()),
        &state.expected_epoch.stream_id,
        state.authority_epoch,
        state.relay_sequence,
        state.native_receive.as_ref(),
    )
}

pub(crate) fn bind_received_mls_application_effect_in_transaction(
    transaction: &Transaction<'_>,
    state: &ReceivedMlsApplicationState,
    opaque_update: &crate::StoredOpaqueUpdate,
) -> Result<(), StoreError> {
    let Some(native) = state.native_receive.as_ref() else {
        return Ok(());
    };
    if opaque_update.scope_id != state.expected_epoch.scope_id
        || opaque_update.stream_id != state.expected_epoch.stream_id
    {
        return Ok(());
    }
    let changed = transaction.execute(
        "UPDATE sync_native_receive_receipts
         SET opaque_update_sequence = ?1
         WHERE scope_id = ?2
           AND lane_id = ?3
           AND epoch = ?4
           AND author_device_id = ?5
           AND lane_sequence = ?6
           AND relay_sequence = ?7
           AND body_identity = ?8
           AND (opaque_update_sequence IS NULL OR opaque_update_sequence = ?1)",
        rusqlite::params![
            to_i64(opaque_update.sequence, crate::StoreNumericField::TrustReceivedMlsApplicationSqlBindReceivedMlsApplicationEffectInTransactionWriteOpaqueUpdateSequence)?,
            &state.expected_epoch.scope_id,
            &state.expected_epoch.stream_id,
            to_i64(native.epoch, crate::StoreNumericField::TrustReceivedMlsApplicationSqlBindReceivedMlsApplicationEffectInTransactionWriteStateExpectedEpochEpoch)?,
            &native.author_device_id,
            to_i64(native.lane_sequence, crate::StoreNumericField::TrustReceivedMlsApplicationSqlBindReceivedMlsApplicationEffectInTransactionWriteNativeLaneSequence)?,
            to_i64(state.relay_sequence, crate::StoreNumericField::TrustReceivedMlsApplicationSqlBindReceivedMlsApplicationEffectInTransactionWriteStateRelaySequence)?,
            &native.body_identity,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn finish_received_mls_application_coordinates_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    authority_epoch: u64,
    relay_sequence: u64,
    native_receive: Option<&NativeReceiveCoordinates>,
) -> Result<(), StoreError> {
    let cursor_sequence = if let Some(native_receive) = native_receive {
        match commit_native_receive_frontier_in_transaction(
            transaction,
            scope_id,
            stream_id,
            native_receive.epoch,
            &native_receive.author_device_id,
            native_receive.lane_sequence,
            relay_sequence,
            &native_receive.body_identity,
        )? {
            NativeReceiveCommitOutcome::Applied => {}
            NativeReceiveCommitOutcome::ExactDuplicate
            | NativeReceiveCommitOutcome::GapLimitExceeded => {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
        }
        native_receive.safe_cursor_sequence
    } else {
        Some(relay_sequence)
    };
    if let Some(cursor_sequence) = cursor_sequence {
        update_sync_accepted_cursor_sequence_in_transaction(
            transaction,
            scope_id,
            stream_id,
            authority_epoch,
            cursor_sequence,
        )?;
    }
    Ok(())
}

pub(crate) fn commit_received_mls_application_without_effect_to_connection(
    connection: &mut rusqlite::Connection,
    state: ReceivedMlsApplicationState,
) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if let Some(outcome) = prepare_received_mls_application_in_transaction(&transaction, &state)? {
        transaction.commit()?;
        return Ok(outcome);
    }
    finish_received_mls_application_in_transaction(&transaction, &state)?;
    transaction.commit()?;
    Ok(ReceivedMlsApplicationOutcome::CursorAdvanced)
}

fn validate_received_mls_application_state(
    state: &ReceivedMlsApplicationState,
) -> Result<(), StoreError> {
    if state.authority_epoch == 0
        || state.relay_sequence == 0
        || required_text_is_invalid(&state.logical_stream_id)
        || state.native_receive.as_ref().is_some_and(|native| {
            required_text_is_invalid(&native.author_device_id)
                || native.lane_sequence == 0
                || crate::validate_body_identity(&native.body_identity).is_err()
                || native.safe_cursor_sequence == Some(0)
                || native
                    .safe_cursor_sequence
                    .is_some_and(|cursor| cursor > state.relay_sequence)
        })
        || state.expected_epoch.scope_id != state.updated_epoch.scope_id
        || state.expected_epoch.stream_id != state.updated_epoch.stream_id
        || state.expected_epoch.epoch != state.updated_epoch.epoch
        || !state
            .expected_epoch
            .exporter_secret
            .constant_time_eq(&state.updated_epoch.exporter_secret)
        || *state.expected_epoch.serialized_group_state
            == *state.updated_epoch.serialized_group_state
    {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}
