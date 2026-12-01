use std::sync::Arc;

use facets_store::{StoreError, StoredSyncOutboxItem};
use facets_sync::{
    AsyncRelayTransport, AttemptReport, DrainConfig, PublishEnvelopeRequest,
    PublishEnvelopeResponse, RelayClientError, RelayFailureClass, SyncAuthorityState,
    SyncProtectionProfile,
};

use super::{
    apply_recorded_sync_outbox_resolution,
    publish_outbox::{
        check_outbox_envelope_before_transmission, outbox_row_sealed_for_older_epoch,
        relay_failure_attempt_report, ClaimedSyncOutboxCancellationCleanup, OutboxEnvelopeCheck,
    },
    run_blocking_sync_phase, RecordedClaimedSyncOutbox, RuntimeSyncAuthorityGrantSource,
};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{
    diagnostics::RuntimeDocumentLaneDiagnostic,
    sync::live::{
        RuntimeLiveSyncGenerationFence, RuntimeLiveSyncSession, RuntimeLiveTransportCheckout,
    },
    LocalStoreHandle,
};

pub(crate) struct EagerDocumentLanePublish {
    session: Arc<RuntimeLiveSyncSession>,
    fence: RuntimeLiveSyncGenerationFence,
    store: LocalStoreHandle,
    claim_owner_id: String,
    outbox_id: u64,
    preceding_outbox_count: Option<u64>,
    diagnostics: Arc<crate::RuntimeDiagnosticsRecorder>,
    authority: SyncAuthorityState,
    author: SpaceSyncGrant,
    unix_clock:
        facets_runtime_foundation::runtime_foundation::runtime_unix_clock::RuntimeUnixClockHandle,
}

enum EagerTransmission {
    Acknowledged(PublishEnvelopeResponse),
    Refused(RelayFailureClass),
    Unsettled,
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    pub fn spawn_eager_document_lane_publish_attempt(
        &self,
        committed: Option<&StoredSyncOutboxItem>,
    ) {
        let Some(attempt) = self.eager_document_lane_publish_attempt(committed) else {
            return;
        };
        let Some(handle) = attempt.session.spawn_handle(&attempt.diagnostics) else {
            attempt.record("deferred", Some("document-lane-eager-spawn-unavailable"));
            return;
        };
        handle.spawn(attempt.run());
    }

    fn eager_document_lane_publish_attempt(
        &self,
        committed: Option<&StoredSyncOutboxItem>,
    ) -> Option<EagerDocumentLanePublish> {
        let committed = committed?;
        if committed.authorship.envelope().protection_profile()
            != SyncProtectionProfile::SpaceDocumentEpoch
        {
            return None;
        }
        let preceding_outbox_count = self.document_lane_preceding_outbox_count(committed);
        let scope_id = committed.authorship.envelope().scope_id.as_str();
        let lane_id = committed.authorship.envelope().stream_id.as_str();
        if self.host.account_over_device_limit() {
            self.record_eager_document_lane_publish(
                "deferred",
                Some("document-lane-eager-device-limit"),
                preceding_outbox_count,
            );
            return None;
        }
        if self.sync.product_service_is_stopped() {
            self.record_eager_document_lane_publish(
                "deferred",
                Some("sync-service-unavailable"),
                preceding_outbox_count,
            );
            return None;
        }
        if !self.host.configured_live_sync_session_connected() {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_LIVE_SESSION_DISCONNECTED,
                crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_LIVE_SESSION_DISCONNECTED,
                false,
            );
            self.record_eager_document_lane_publish(
                "deferred",
                Some("document-lane-eager-live-session-unavailable"),
                preceding_outbox_count,
            );
            return None;
        }
        if !self
            .host
            .live_sync_scope_is_subscribed(&facets_sync::ScopeId::from(scope_id), lane_id)
        {
            self.record_eager_document_lane_publish(
                "deferred",
                Some("document-lane-eager-subscription-inactive"),
                preceding_outbox_count,
            );
            return None;
        }
        let actor = match self.host.live_sync_actor_handle() {
            Ok(actor) => actor,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_LIVE_ACTOR_UNAVAILABLE,
                    error.source_cause_diagnostic_class(),
                    false,
                );
                self.record_eager_document_lane_publish(
                    "deferred",
                    Some("document-lane-eager-live-session-unavailable"),
                    preceding_outbox_count,
                );
                return None;
            }
        };
        let checked_author = match self.load_sync_authority(
            &facets_sync::ScopeId::from(scope_id),
            lane_id,
            None,
        ) {
            Ok(authority) => match self.space_grant_for_sync_outbox_authority(
                &authority,
                RuntimeSyncAuthorityGrantSource::Persisted,
            ) {
                Ok(author) => Some((authority, author)),
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_AUTHOR_GRANT, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
                    None
                }
            },
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_LOAD_AUTHORITY, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                None
            }
        };
        let Some((authority, author)) = checked_author else {
            self.record_eager_document_lane_publish(
                "deferred",
                Some("document-lane-eager-authority-unavailable"),
                preceding_outbox_count,
            );
            return None;
        };
        Some(EagerDocumentLanePublish {
            authority,
            author,
            fence: self.host.live_sync_generation_fence(actor.generation),
            session: actor.session,
            store: Arc::clone(self.store),
            claim_owner_id: self.sync.outbox_claim_owner_id().to_string(),
            outbox_id: committed.outbox_id,
            preceding_outbox_count,
            diagnostics: Arc::clone(self.diagnostics),
            unix_clock: self.host.handle(),
        })
    }

    fn document_lane_preceding_outbox_count(
        &self,
        committed: &StoredSyncOutboxItem,
    ) -> Option<u64> {
        let author_device_id = committed.author_device_id.as_deref()?;
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return None;
        };
        let state = match store.load_sync_lane_sender_state(
            &committed.authorship.envelope().scope_id,
            &committed.authorship.envelope().stream_id,
            committed.authorship.envelope().protection_profile(),
            0,
            author_device_id,
        ) {
            Ok(state) => state,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_SENDER_STATE_READ, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                return None;
            }
        };
        state?.unresolved_count().checked_sub(1)
    }

    fn record_eager_document_lane_publish(
        &self,
        status: &'static str,
        error_category: Option<&'static str>,
        preceding_outbox_count: Option<u64>,
    ) {
        self.diagnostics
            .record_runtime_document_lane(eager_document_lane_publish_diagnostic(
                status,
                error_category,
                preceding_outbox_count,
            ));
    }
}

impl EagerDocumentLanePublish {
    async fn run(self) {
        if let Err(error) = self.fence.ensure_current() {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_FENCE_BEFORE_TRANSPORT,
                error.source_cause_diagnostic_class(),
                false,
            );
            self.record(
                "deferred",
                Some("document-lane-eager-transport-unavailable"),
            );
            return;
        }
        let mut transport = self.session.checkout_transport().await;
        if let Err(error) = self.fence.ensure_current() {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_FENCE_AFTER_TRANSPORT_CHECKOUT, error.source_cause_diagnostic_class(), false);
            self.record(
                "deferred",
                Some("document-lane-eager-transport-unavailable"),
            );
            return;
        }
        let Some(now_unix_ms) = self.unix_clock.now_unix_ms() else {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_CLAIM_CLOCK,
                crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_POSITIVE_CLOCK_UNAVAILABLE,
                false,
            );
            self.record("deferred", Some("document-lane-eager-claim-unavailable"));
            return;
        };
        let Some(claimed) = self.claim_committed_row(now_unix_ms) else {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_CLAIM_NOT_AVAILABLE,
                crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_CLAIM_ROW_UNAVAILABLE,
                false,
            );
            self.record("deferred", Some("document-lane-eager-claim-unavailable"));
            return;
        };
        let mut release_unless_confirmed = ClaimedSyncOutboxCancellationCleanup::new(
            self.diagnostics.runtime_diagnostics_handle(),
            Arc::clone(&self.store),
            claimed.outbox_id,
            self.claim_owner_id.clone(),
            now_unix_ms,
        );
        if claimed.authorship.is_pending()
            || outbox_row_sealed_for_older_epoch(&claimed, &self.author, false)
        {
            self.record(
                "deferred",
                Some("document-lane-eager-row-awaiting-reauthor"),
            );
            return;
        }
        let config = DrainConfig::default();
        let mut recorded = RecordedClaimedSyncOutbox::new(claimed.clone());
        match check_outbox_envelope_before_transmission(
            &self.diagnostics,
            &self.store,
            claimed.authorship.envelope(),
            Some(&self.author),
            Some(&self.authority),
            claimed.status == facets_store::SyncOutboxStatus::Sent,
            config.max_serialized_payload_bytes,
        ) {
            OutboxEnvelopeCheck::Transmit => {}
            OutboxEnvelopeCheck::Wait(waiting) => {
                recorded.settle_claimed_attempt(waiting, now_unix_ms);
                if self.settle_eager_publication(recorded, now_unix_ms).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_WAIT_SETTLEMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false); }).is_ok()
                {
                    release_unless_confirmed.disarm();
                }
                self.record("deferred", Some("document-lane-eager-row-waits"));
                return;
            }
            OutboxEnvelopeCheck::LostPublish => {
                recorded.settle_claimed_attempt(
                    AttemptReport::NotAllowed(facets_sync::RefusalReason::PublishDenied),
                    now_unix_ms,
                );
                if self.settle_eager_publication(recorded, now_unix_ms).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_LOST_PUBLISH_SETTLEMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false); }).is_ok() {
                    release_unless_confirmed.disarm();
                }
                self.record("deferred", Some("document-lane-eager-author-lost-publish"));
                return;
            }
        }
        let transmission = self
            .publish_committed_envelope(&claimed, &mut transport, now_unix_ms)
            .await;
        drop(transport);
        match transmission {
            EagerTransmission::Acknowledged(response) => {
                recorded.mark_published_at_relay_sequence(response.relay_sequence);
                if self.settle_eager_publication(recorded, now_unix_ms).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_ACKNOWLEDGED_SETTLEMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false); }).is_ok() {
                    release_unless_confirmed.disarm();
                    self.record("confirmed", None);
                } else {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_CONFIRMATION_UNSETTLED, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_EAGER_SETTLEMENT_FAILED, false);
                    self.record(
                        "deferred",
                        Some("document-lane-eager-confirmation-failed"),
                    );
                }
            }
            EagerTransmission::Refused(failure) => {
                let attempt = relay_failure_attempt_report(&self.diagnostics, &failure);
                recorded.settle_claimed_attempt(attempt, now_unix_ms);
                if attempt != AttemptReport::RelayRefusedScope
                    && self.settle_eager_publication(recorded, now_unix_ms).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_REFUSED_SETTLEMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false); }).is_ok()
                {
                    release_unless_confirmed.disarm();
                }
                self.record("deferred", Some("document-lane-eager-publish-refused"));
            }
            EagerTransmission::Unsettled => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_TRANSMISSION_UNSETTLED,
                    crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_EAGER_TRANSMISSION_UNSETTLED,
                    false,
                );
                self.record(
                    "deferred",
                    Some("document-lane-eager-transport-unavailable"),
                );
            }
        }
    }

    fn record(&self, status: &'static str, error_category: Option<&'static str>) {
        self.diagnostics
            .record_runtime_document_lane(eager_document_lane_publish_diagnostic(
                status,
                error_category,
                self.preceding_outbox_count,
            ));
    }

    fn claim_committed_row(&self, now_unix_ms: u64) -> Option<StoredSyncOutboxItem> {
        run_blocking_sync_phase(|| {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(&self.diagnostics)
            else {
                return None;
            };
            match store.claim_document_sync_outbox_item_for_owner(
                now_unix_ms,
                &self.claim_owner_id,
                self.outbox_id,
            ) {
                Ok(claimed) => claimed,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_CLAIM_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                    None
                }
            }
        })
    }

    async fn publish_committed_envelope(
        &self,
        claimed: &StoredSyncOutboxItem,
        transport: &mut RuntimeLiveTransportCheckout<'_>,
        now_unix_ms: u64,
    ) -> EagerTransmission {
        let expected_history_generation =
            AsyncRelayTransport::last_history_generation(transport.transport_mut())
                .map(str::to_string);
        let may_transmit = run_blocking_sync_phase(|| {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(&self.diagnostics)
            else {
                return None;
            };
            match store.prepare_sync_outbox_transmission(
                claimed.outbox_id,
                &self.claim_owner_id,
                claimed.status == facets_store::SyncOutboxStatus::Sent,
                now_unix_ms,
            ) {
                Ok(prepared) => Some(prepared),
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_PREPARE_TRANSMISSION_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                    None
                }
            }
        });
        if may_transmit != Some(true) {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_PREPARATION_UNSETTLED, if may_transmit.is_some() { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_TRANSMISSION_PREPARATION_REFUSED } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_TRANSMISSION_PREPARATION_UNAVAILABLE }, false);
            return EagerTransmission::Unsettled;
        }
        let published: Result<PublishEnvelopeResponse, RelayClientError> = transport
            .transport_mut()
            .publish_document_async(
                PublishEnvelopeRequest {
                    envelope: claimed.authorship.envelope().clone(),
                },
                expected_history_generation,
            )
            .await;
        let published = published.map_err(|error| {
            AsyncRelayTransport::classify_publish_error(transport.transport_mut(), &error)
        });
        if let Err(error) = self.fence.ensure_current() {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_FENCE_AFTER_PUBLISH,
                error.source_cause_diagnostic_class(),
                false,
            );
            return EagerTransmission::Unsettled;
        }
        match published {
            Ok(response) => EagerTransmission::Acknowledged(response),
            Err(failure) => EagerTransmission::Refused(failure),
        }
    }

    fn settle_eager_publication(
        &self,
        recorded: RecordedClaimedSyncOutbox,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        let resolution = recorded.into_resolution().ok_or_else(|| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_SETTLEMENT_RESOLUTION_ABSENT,
                crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SETTLEMENT_RESOLUTION_ABSENT,
                false,
            );
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
        })?;
        run_blocking_sync_phase(|| {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?;
            apply_recorded_sync_outbox_resolution(store.as_mut(), &self.claim_owner_id, resolution, now_unix_ms).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_EAGER_SETTLEMENT_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false); })
        })
    }
}

fn eager_document_lane_publish_diagnostic(
    status: &'static str,
    error_category: Option<&'static str>,
    preceding_outbox_count: Option<u64>,
) -> RuntimeDocumentLaneDiagnostic {
    RuntimeDocumentLaneDiagnostic {
        message_code: "document-lane-eager-publish",
        status,
        error_category,
        expected_part_count: None,
        authored_part_count: None,
        receipted_part_count: None,
        fetched_count: None,
        applied_count: None,
        denied_count: None,
        document_count: Some(1),
        outbox_count: preceding_outbox_count,
        opaque_update_count: None,
        mutation_ledger_count: None,
        search_projection_count: None,
    }
}
