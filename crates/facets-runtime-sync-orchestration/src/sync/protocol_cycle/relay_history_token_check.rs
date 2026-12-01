use super::{
    run_blocking_sync_phase, AsyncRelayTransport, ReplayApplyError, ReplayRequest, StoreError,
    StreamHeadRequest,
};
use facets_store::{RelayHistoryReanchor, RelayHistoryStopKind, RelayHistoryToken};

struct HeldRelayHistory {
    accepted_cursor: Option<u64>,
    accepted_epoch: Option<u64>,
    token: RelayHistoryToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelayHistoryTokenVerdict {
    Verified,
    Unverified,
    Contradicted,
}

fn relay_history_token_verdict(
    accepted_cursor: Option<u64>,
    held_cursor_row: Option<&str>,
    relay_cursor_row: Option<&str>,
) -> RelayHistoryTokenVerdict {
    match (accepted_cursor, held_cursor_row, relay_cursor_row) {
        (None, _, _) => RelayHistoryTokenVerdict::Verified,
        (Some(_), Some(held), Some(relay)) if held == relay => RelayHistoryTokenVerdict::Verified,
        (Some(_), Some(_), Some(_)) => RelayHistoryTokenVerdict::Contradicted,
        (Some(_), _, _) => RelayHistoryTokenVerdict::Unverified,
    }
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    pub(super) async fn verify_relay_history_token_async<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        device_label: Option<&str>,
    ) -> Result<(), ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let held = run_blocking_sync_phase(|| -> Result<HeldRelayHistory, StoreError> {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let native_cursor = store.load_sync_accepted_cursor_sequence(scope_id, stream_id)?;
            let document_cursor = store
                .load_document_route_cursor(scope_id, stream_id)?
                .map(|cursor| cursor.accepted_cursor_sequence)
                .filter(|cursor| *cursor > 0);
            Ok(HeldRelayHistory {
                accepted_cursor: native_cursor.max(document_cursor),
                accepted_epoch: store
                    .load_sync_authority_state(scope_id, stream_id)?
                    .map(|stored| stored.authority.accepted_epoch),
                token: store.load_relay_history_token(scope_id, stream_id)?,
            })
        })
        .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let response = match transport
            .replay_async(ReplayRequest {
                accepted_epoch: held.accepted_epoch,
                device_label: device_label.map(str::to_string),
                ..ReplayRequest::new(
                    scope_id.clone(),
                    stream_id,
                    None,
                    held.accepted_cursor,
                    held.accepted_cursor,
                    Some(1),
                )
            })
            .await
        {
            Ok(response) => response,
            Err(error) if transport.refused_as_relay_behind(&error) => {
                if self
                    .reanchor_after_announced_restore_async(
                        transport,
                        scope_id,
                        stream_id,
                        device_label,
                    )
                    .await?
                {
                    return Ok(());
                }
                return self
                    .host
                    .diagnose_replay_store_result(
                        crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                        Err(StoreError::RelayHistoryReplaced),
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_2,
                    )
                    .map_err(|error| ReplayApplyError::Sink(error.into()));
            }
            Err(error) => return Err(ReplayApplyError::Transport(error)),
        };
        match relay_history_token_verdict(
            held.accepted_cursor,
            held.token.cursor_row_identity.as_deref(),
            response.after_row_identity.as_deref(),
        ) {
            RelayHistoryTokenVerdict::Contradicted => self
                .host
                .diagnose_replay_store_result(
                    crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                    Err(StoreError::RelayHistoryReplaced),
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_5,
                )
                .map_err(|error| ReplayApplyError::Sink(error.into())),
            RelayHistoryTokenVerdict::Verified
                if held.token.stream_stop == Some(RelayHistoryStopKind::Behind) =>
            {
                run_blocking_sync_phase(|| {
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                        .clear_relay_history_stop(scope_id, stream_id, RelayHistoryStopKind::Behind)
                })
                .map_err(|error| ReplayApplyError::Sink(error.into()))?;
                Ok(())
            }
            RelayHistoryTokenVerdict::Verified | RelayHistoryTokenVerdict::Unverified => Ok(()),
        }
    }

    pub(super) async fn reanchor_after_announced_restore_async<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        device_label: Option<&str>,
    ) -> Result<bool, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let head = transport
            .head_async(StreamHeadRequest {
                device_label: device_label.map(str::to_string),
                ..StreamHeadRequest::new(scope_id.clone(), stream_id)
            })
            .await
            .map_err(ReplayApplyError::Transport)?;
        let relay_generation = transport.last_history_generation().map(str::to_owned);
        let outcome = match (head.restore_announcement, relay_generation) {
            (Some(announcement), Some(relay_generation))
                if head.scope_id == *scope_id && head.stream_id == stream_id =>
            {
                run_blocking_sync_phase(|| {
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                        .reanchor_relay_history(
                            scope_id,
                            stream_id,
                            &announcement.restored_from_generation,
                            &relay_generation,
                            announcement.restored_head_relay_sequence,
                        )
                })
                .map_err(|error| ReplayApplyError::Sink(error.into()))?
            }
            _ => RelayHistoryReanchor::NotRestoredFromHeldGeneration,
        };
        if outcome != RelayHistoryReanchor::Reanchored {
            self.bind_relay_history_generation_header(transport, scope_id, stream_id)?;
            return Ok(false);
        }
        Ok(true)
    }

    pub(super) fn relay_history_space_stopped(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, StoreError> {
        run_blocking_sync_phase(|| {
            load_relay_history_token(self.store, self.diagnostics, scope_id, stream_id)
                .map(|token| token.space_stopped)
        })
    }

    pub(super) fn ensure_space_relay_history_running(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        if self.relay_history_space_stopped(scope_id, stream_id)? {
            return Err(crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceRelayHistoryStopped,
            });
        }
        Ok(())
    }

    pub(super) fn relay_row_identities(
        &self,
        envelopes: &[facets_sync::SyncEnvelope],
        relay_sequences: &[u64],
    ) -> Result<Vec<(u64, String)>, crate::RuntimeStoreAccessError> {
        envelopes
            .iter()
            .zip(relay_sequences)
            .map(|(envelope, relay_sequence)| {
                let identity = envelope.relay_row_identity().map_err(|error| {
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &error,
                        ),
                        false,
                    );
                    crate::RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::NativeReplayContentIdentityInvalid,
                    }
                })?;
                Ok((*relay_sequence, identity))
            })
            .collect()
    }

    pub(super) fn stage_relay_row_identities(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        fetched_rows: &[(u64, String)],
    ) -> Result<(), StoreError> {
        if fetched_rows.is_empty() {
            return Ok(());
        }
        run_blocking_sync_phase(|| {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .stage_relay_row_identities(scope_id, stream_id, fetched_rows)
        })
    }
}

pub(crate) fn load_relay_history_token(
    store: &crate::LocalStoreHandle,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<RelayHistoryToken, StoreError> {
    store
        .main_store_handle_lock_or_record_unavailable(diagnostics)?
        .load_relay_history_token(scope_id, stream_id)
}
