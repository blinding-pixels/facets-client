use crate::sync::courier_startup_registry::{
    CourierLogicalSelector, CourierNativeReceiverEntry, CourierReceiverEntry,
};
use facets_crypto::EnvelopeKind;
use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::ReceivedControlEnvelopeStep;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProjectionReceiveOutcome;
use facets_store::{StoreError, StoredSyncOutboxItem};
use facets_sync::{ClaimedOutboxEnvelope, OpenMlsReplayEnvelopeOutcome, SyncEnvelope};

use crate::LocalRuntimeStore;

pub(crate) const RELAY_REPLAY_UPDATE_ORIGIN: &str = "relay-replay";

pub(crate) fn dispatch_openmls_replay_envelope(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    authority: &facets_sync::SyncAuthorityState,
    public_data: &facets_sync::RelaySignedHeader,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    origin_id: &str,
    covered_by_snapshot: bool,
    native_receive: Option<facets_store::NativeReceiveCoordinates>,
    author_signing_public_key: &[u8],
    now_unix_ms: u64,
) -> Result<Option<OpenMlsReplayEnvelopeOutcome>, StoreError> {
    if let Some(outcome) = runtime.host.commit_replayed_local_openmls_publish_receipt(
        authority,
        envelope,
        relay_sequence,
        native_receive.as_ref(),
        now_unix_ms,
    )? {
        return Ok(Some(
            OpenMlsReplayEnvelopeOutcome::AlreadyAppliedLocalPublish { outcome },
        ));
    }
    let keying_epoch_result = runtime
        .host
        .openmls_sync_application_requires_epoch_catchup(envelope);
    if runtime.host.diagnose_replay_store_result(
        crate::RuntimeDiagnosticStage::REPLAY_KEYING_EPOCH_CHECK,
        keying_epoch_result,
        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_KEYING_EPOCH_CHECK_1,
    )? {
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::AuthorityCatchupRequired));
    }
    match open_and_apply_openmls_replay_envelope(
        runtime,
        authority,
        public_data,
        envelope,
        relay_sequence,
        origin_id,
        covered_by_snapshot,
        native_receive,
        author_signing_public_key,
    ) {
        Ok(Some(OpenMlsReplayEnvelopeOutcome::Applied {
            outcome: facets_sync::ReplayAppendOutcome::CursorAdvanced,
            ..
        })) => Ok(Some(OpenMlsReplayEnvelopeOutcome::RejectedWithProgress)),
        Err(StoreError::InvalidEnvelope { .. }) => {
            Ok(Some(OpenMlsReplayEnvelopeOutcome::InvalidBody))
        }
        Err(StoreError::InvalidEnvelopeScopeClosedNotice(error)) => {
            runtime.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                facets_runtime_foundation::diagnostics::runtime_scope_closed_notice_error_class(
                    &error,
                ),
                false,
            );
            Ok(Some(OpenMlsReplayEnvelopeOutcome::InvalidBody))
        }
        applied => applied,
    }
}

fn open_and_apply_openmls_replay_envelope(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    authority: &facets_sync::SyncAuthorityState,
    public_data: &facets_sync::RelaySignedHeader,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    origin_id: &str,
    covered_by_snapshot: bool,
    native_receive: Option<facets_store::NativeReceiveCoordinates>,
    author_signing_public_key: &[u8],
) -> Result<Option<OpenMlsReplayEnvelopeOutcome>, StoreError> {
    if let Some(control_entry) = runtime.courier_dispatch.control(envelope.kind) {
        let CourierReceiverEntry::GuardTakingControl {
            already_applied,
            received,
        } = &control_entry.receiver
        else {
            unreachable!()
        };
        let control =
            replay_control_from_openmls_envelope(envelope, public_data, relay_sequence, Vec::new());
        let mut store = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?;
        let current_authority_result = store
            .load_sync_authority_state(&envelope.scope_id, &envelope.stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        runtime
                            .diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            });
        let current_authority = match current_authority_result {
            Ok(authority) => authority,
            Err(error) => {
                drop(store);
                return runtime.host.diagnose_replay_store_result(
                    crate::RuntimeDiagnosticStage::REPLAY_AUTHORITY_LOAD,
                    Err(error),
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_AUTHORITY_LOAD_1,
                );
            }
        };
        if let Some(current_authority) = current_authority.filter(|authority| {
            native_receive.is_none() && authority.authority.accepted_epoch == envelope.epoch
        }) {
            let cursor_result = already_applied(
                runtime.host,
                store,
                control,
                current_authority,
                author_signing_public_key,
            );
            let outcome = runtime.host.diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_CONTROL_CURSOR,
                cursor_result,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_CONTROL_CURSOR_1,
            )?;
            return Ok(Some(OpenMlsReplayEnvelopeOutcome::AlreadyAppliedControl {
                outcome,
            }));
        }
        drop(store);
        let process_result =
            runtime
                .host
                .process_openmls_sync_application_message(authority, envelope, public_data);
        let mut processed = runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
            process_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_APPLICATION_AUTHORITY_1,
        )?;
        processed.set_native_receive(native_receive);
        let diagnostic_attempt = processed.diagnostic_attempt();
        let payload = processed.payload().clone();
        let control_result = received(
            runtime.host,
            replay_control_from_openmls_envelope(
                envelope,
                public_data,
                relay_sequence,
                payload.payload_bytes.clone(),
            ),
            processed,
        );
        let outcome = match runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_CONTROL_COMMIT,
            control_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_CONTROL_COMMIT_1,
        )? {
            ReceivedControlEnvelopeStep::Settled(outcome) => outcome,
            ReceivedControlEnvelopeStep::HeldForInheritedParticipantAssertion => {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                });
            }
        };
        record_persisted_openmls_application(
            runtime,
            diagnostic_attempt,
            outcome,
            "authority-control",
        );
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::Applied {
            outcome,
            payload,
        }));
    }
    let process_result =
        runtime
            .host
            .process_openmls_sync_application_message(authority, envelope, public_data);
    let mut processed = runtime.host.diagnose_replay_store_result(
        crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
        process_result,
        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_APPLICATION_AUTHORITY_2,
    )?;
    processed.set_native_receive(native_receive);
    let diagnostic_attempt = processed.diagnostic_attempt();
    let payload = processed.payload().clone();
    let mut store = runtime
        .store
        .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?;
    let deleted_stream_result =
        store.is_deleted_surface_stream(&payload.scope_id, &payload.stream_id);
    let removed_device_row_line = (envelope.kind == EnvelopeKind::Update).then(|| {
        facets_authority_judge::removed_device_row_line(
            authority,
            &public_data.author_participant_id,
            envelope.epoch,
            &envelope.stream_id,
            relay_sequence,
            |removal_epoch| {
                store.load_applied_removal_frozen_heads(&authority.scope_id, removal_epoch)
            },
        )
    });
    drop(store);
    let deleted = runtime.host.diagnose_replay_store_result(
        crate::RuntimeDiagnosticStage::REPLAY_DELETED_STREAM_CHECK,
        deleted_stream_result,
        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_DELETED_STREAM_CHECK_1,
    )?;
    if deleted || covered_by_snapshot {
        let entry =
            runtime
                .courier_dispatch
                .select_logical(&payload.stream_id, envelope.kind, true, false);
        let CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Mls(receive)) =
            &entry.receiver
        else {
            unreachable!()
        };
        let commit_result =
            receive(runtime.host, processed, relay_sequence, origin_id).and_then(|outcome| {
                runtime
                    .host
                    .received_mls_application_outcome_to_replay(outcome)
            });
        runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_DELETED_STREAM_COMMIT,
            commit_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_DELETED_STREAM_COMMIT_1,
        )?;
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::RejectedWithProgress));
    }
    let removed_device = runtime
        .host
        .diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_REMOVAL_CUTOFF_REQUIRED,
            removed_device_row_line.transpose(),
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_REMOVAL_CUTOFF_REQUIRED_1,
)?
        .is_some_and(|line| line.refuses_row());
    let entry = runtime.courier_dispatch.select_logical(
        &payload.stream_id,
        envelope.kind,
        false,
        removed_device,
    );
    if entry.descriptor.selector == CourierLogicalSelector::RemovedDeviceUpdate {
        let CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::RemovedDevice(receive)) =
            &entry.receiver
        else {
            unreachable!()
        };
        let refusal_result = receive(
            runtime.host,
            authority,
            envelope,
            relay_sequence,
            processed.native_receive(),
        )
        .map(|()| facets_sync::ReplayAppendOutcome::CursorAdvanced);
        runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_REMOVAL_CUTOFF_REQUIRED,
            refusal_result,
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_REMOVAL_CUTOFF_REQUIRED_2,
)?;
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::RejectedWithProgress));
    }
    if entry.descriptor.selector == CourierLogicalSelector::FilesTree {
        let CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Replay(receive)) =
            &entry.receiver
        else {
            unreachable!()
        };
        let commit_result = receive(
            runtime.host,
            public_data,
            processed,
            relay_sequence,
            origin_id,
        );
        let outcome = runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_FILES_TREE_COMMIT,
            commit_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_FILES_TREE_COMMIT_1,
        )?;
        record_persisted_openmls_application(runtime, diagnostic_attempt, outcome, "files-tree");
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::Applied {
            outcome,
            payload,
        }));
    }
    if entry.descriptor.selector == CourierLogicalSelector::SpaceAuthorityUpdate {
        let CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Projection(receive)) =
            &entry.receiver
        else {
            unreachable!()
        };
        let commit_result = receive(
            runtime.host,
            authority,
            public_data,
            processed,
            relay_sequence,
            origin_id,
        );
        let outcome = runtime.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_PROJECTION_COMMIT,
            commit_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_PROJECTION_COMMIT_1,
        )?;
        if matches!(outcome, ProjectionReceiveOutcome::RejectedWithProgress) {
            return Ok(Some(OpenMlsReplayEnvelopeOutcome::RejectedWithProgress));
        }
        let ProjectionReceiveOutcome::Applied(outcome) = outcome else {
            unreachable!()
        };
        record_persisted_openmls_application(
            runtime,
            diagnostic_attempt,
            outcome,
            "projection-update",
        );
        return Ok(Some(OpenMlsReplayEnvelopeOutcome::Applied {
            outcome,
            payload,
        }));
    }
    let CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Mls(receive)) =
        &entry.receiver
    else {
        unreachable!()
    };
    let commit_result =
        receive(runtime.host, processed, relay_sequence, origin_id).and_then(|outcome| {
            runtime
                .host
                .received_mls_application_outcome_to_replay(outcome)
        });
    let outcome = runtime.host.diagnose_replay_store_result(
        crate::RuntimeDiagnosticStage::REPLAY_UPDATE_COMMIT,
        commit_result,
        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PERSIST_RESULT_UPDATE_COMMIT_1,
    )?;
    record_persisted_openmls_application(runtime, diagnostic_attempt, outcome, "opaque-product");
    Ok(Some(OpenMlsReplayEnvelopeOutcome::Applied {
        outcome,
        payload,
    }))
}

fn record_persisted_openmls_application(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    attempt: Option<facets_runtime_foundation::runtime_foundation::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt>,
    outcome: facets_sync::ReplayAppendOutcome,
    application_semantic: &'static str,
) {
    if outcome == facets_sync::ReplayAppendOutcome::Appended {
        runtime.host.record_openmls_application_persisted(
            attempt.map(|attempt| attempt.with_application_semantic(application_semantic)),
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedClaimedSyncOutboxResolution {
    Deferred {
        outbox_id: u64,
        wait_kind: Option<&'static str>,
    },
    Published {
        outbox_id: u64,
        relay_acknowledgement: RecordedSyncOutboxRelayAcknowledgement,
        cursor_sequence: Option<u64>,
    },
    Waiting {
        outbox_id: u64,
        next_retry_unix_ms: u64,
    },
    RefusedForLostPublish {
        outbox_id: u64,
        next_retry_unix_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedSyncOutboxRelayAcknowledgement {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
    epoch: u64,
    relay_sequence: u64,
}

pub struct RecordedClaimedSyncOutbox {
    claimed: Option<ClaimedOutboxEnvelope>,
    resolution: Option<RecordedClaimedSyncOutboxResolution>,
}

impl RecordedClaimedSyncOutbox {
    pub(crate) fn new(item: StoredSyncOutboxItem) -> Self {
        Self {
            claimed: Some(ClaimedOutboxEnvelope {
                outbox_id: item.outbox_id,
                envelope: item.authorship.envelope().clone(),
                attempt_count: item.attempt_count,
            }),
            resolution: None,
        }
    }

    pub(crate) fn into_resolution(self) -> Option<RecordedClaimedSyncOutboxResolution> {
        self.resolution
    }

    pub(crate) fn claimed_envelope(&self) -> Option<&facets_sync::SyncEnvelope> {
        self.claimed.as_ref().map(|claimed| &claimed.envelope)
    }

    pub(crate) fn defer(&mut self) {
        let Some(claimed) = self.claimed.as_ref() else {
            return;
        };
        self.resolution = Some(RecordedClaimedSyncOutboxResolution::Deferred {
            outbox_id: claimed.outbox_id,
            wait_kind: None,
        });
    }

    pub(crate) fn mark_published_at_relay_sequence(&mut self, relay_sequence: u64) {
        let Some(claimed) = self.claimed.as_ref() else {
            return;
        };
        self.resolution = Some(RecordedClaimedSyncOutboxResolution::Published {
            outbox_id: claimed.outbox_id,
            relay_acknowledgement: RecordedSyncOutboxRelayAcknowledgement {
                scope_id: claimed.envelope.scope_id.clone(),
                stream_id: claimed.envelope.stream_id.clone(),
                epoch: claimed.envelope.epoch,
                relay_sequence,
            },
            cursor_sequence: Some(relay_sequence),
        });
    }

    pub(crate) fn settle_claimed_attempt(
        &mut self,
        report: facets_sync::AttemptReport,
        now_unix_ms: u64,
    ) {
        let Some(claimed) = self.claimed.as_ref() else {
            return;
        };
        if let Some(resolution) = settled_outbox_resolution(
            claimed.outbox_id,
            report,
            claimed.attempt_count,
            now_unix_ms,
        ) {
            self.resolution = Some(resolution);
        }
    }
}

pub(crate) fn held_wait_kind(verdict: facets_sync::RowVerdict) -> Option<&'static str> {
    match verdict {
        facets_sync::RowVerdict::Wait(wait) => Some(wait.kind_label()),
        facets_sync::RowVerdict::Retry(_)
        | facets_sync::RowVerdict::Refuse(_)
        | facets_sync::RowVerdict::ReasonGone(_) => None,
    }
}

pub(crate) fn settled_outbox_resolution(
    outbox_id: u64,
    report: facets_sync::AttemptReport,
    attempt_count: u64,
    now_unix_ms: u64,
) -> Option<RecordedClaimedSyncOutboxResolution> {
    let settlement = facets_sync::settle_attempt(report, attempt_count, now_unix_ms)?;
    let Some(next_retry_unix_ms) = settlement.next_attempt_unix_ms else {
        return Some(RecordedClaimedSyncOutboxResolution::Deferred {
            outbox_id,
            wait_kind: held_wait_kind(settlement.verdict),
        });
    };
    Some(match settlement.verdict {
        facets_sync::RowVerdict::Refuse(_) | facets_sync::RowVerdict::ReasonGone(_) => {
            RecordedClaimedSyncOutboxResolution::RefusedForLostPublish {
                outbox_id,
                next_retry_unix_ms,
            }
        }
        facets_sync::RowVerdict::Retry(_) | facets_sync::RowVerdict::Wait(_) => {
            RecordedClaimedSyncOutboxResolution::Waiting {
                outbox_id,
                next_retry_unix_ms,
            }
        }
    })
}

pub fn apply_recorded_sync_outbox_resolution(
    store: &mut dyn LocalRuntimeStore,
    claim_owner_id: &str,
    resolution: RecordedClaimedSyncOutboxResolution,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    match resolution {
        RecordedClaimedSyncOutboxResolution::Deferred {
            outbox_id,
            wait_kind,
        } => store
            .release_sync_outbox_claim(outbox_id, claim_owner_id, wait_kind, now_unix_ms)?
            .then_some(())
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }),
        RecordedClaimedSyncOutboxResolution::Published {
            outbox_id,
            relay_acknowledgement:
                RecordedSyncOutboxRelayAcknowledgement {
                    scope_id,
                    stream_id,
                    epoch,
                    relay_sequence,
                },
            ..
        } => store.mark_sync_outbox_published_with_relay_receipt(
            outbox_id,
            claim_owner_id,
            &scope_id,
            &stream_id,
            epoch,
            relay_sequence,
            now_unix_ms,
        ),
        RecordedClaimedSyncOutboxResolution::Waiting {
            outbox_id,
            next_retry_unix_ms,
        } => store.mark_sync_outbox_waiting(
            outbox_id,
            claim_owner_id,
            Some(next_retry_unix_ms),
            None,
            now_unix_ms,
        ),
        RecordedClaimedSyncOutboxResolution::RefusedForLostPublish {
            outbox_id,
            next_retry_unix_ms,
        } => store.refuse_claimed_sync_outbox_for_lost_publish(
            outbox_id,
            claim_owner_id,
            next_retry_unix_ms,
            now_unix_ms,
        ),
    }
}

pub(crate) use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::replay_control_from_openmls_envelope;
