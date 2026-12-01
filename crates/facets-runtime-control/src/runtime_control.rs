pub use facets_runtime_foundation::RuntimeControlHost;

pub struct RuntimeControl<'a, H: RuntimeControlHost + ?Sized> {
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: RuntimeControlHost + ?Sized> RuntimeControl<'a, H> {
    pub fn new(
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            store,
            diagnostics,
            host,
        }
    }
}

#[path = "runtime_control/control_authority_persistence_policy.rs"]
pub mod control_authority_persistence_policy;

use facets_authority_judge::evaluate_replay_envelope;
pub use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::{
    ReceivedControlEnvelopeStep, RuntimeControlAdmissionSource, RuntimeControlAdmissionSourceKind,
    RuntimeControlEnvelopePayload, SyncAuthorityPersistenceAuthorization,
};
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_store::{NewSyncAuthorityState, StoreError};
use facets_sync::{ReplayAppendOutcome, ReplayControlEnvelope};

use crate::{
    runtime_control::control_authority_persistence_policy::ensure_sync_authority_persistence_authorized,
    AdmittedParticipantIdentityVerdict, LocalRuntimeStore,
};

impl<H: RuntimeControlHost + ?Sized> RuntimeControl<'_, H> {
    pub fn apply_received_openmls_control_envelope(
        &self,
        control: ReplayControlEnvelope,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<ReceivedControlEnvelopeStep, StoreError> {
        let payload = RuntimeControlEnvelopePayload::decode(
            &control.payload_bytes,
            self.diagnostics,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_CONTROL_RECEIVED_CODEC_DECODE,
        )?;
        if self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_sync_authority_state(&control.scope_id, &control.stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?
            .is_some()
        {
            return Ok(ReceivedControlEnvelopeStep::Settled(
                ReplayAppendOutcome::Rejected,
            ));
        }
        payload.validate_envelope_binding(&control.scope_id, &control.stream_id, control.epoch)?;
        match self
            .host
            .verify_bootstrapped_participants_against_published_assertions(
                &payload.next_authority.authority,
            )? {
            AdmittedParticipantIdentityVerdict::Verified => {}
            AdmittedParticipantIdentityVerdict::AssertionUnavailable => {
                return Ok(ReceivedControlEnvelopeStep::HeldForInheritedParticipantAssertion);
            }
            AdmittedParticipantIdentityVerdict::AssertionMissing => {
                return Ok(ReceivedControlEnvelopeStep::Settled(
                    self.host.refuse_joiner_control_admission(
                        crate::RuntimeDiagnosticErrorClass::INHERITED_PARTICIPANT_ASSERTION_MISSING,
                    ),
                ));
            }
            AdmittedParticipantIdentityVerdict::AssertionInvalid => {
                return Ok(ReceivedControlEnvelopeStep::Settled(
                    self.host.refuse_joiner_control_admission(
                        crate::RuntimeDiagnosticErrorClass::INHERITED_PARTICIPANT_ASSERTION_INVALID,
                    ),
                ));
            }
            AdmittedParticipantIdentityVerdict::AccountKeyMismatch => return Ok(
                ReceivedControlEnvelopeStep::Settled(self.host.refuse_joiner_control_admission(
                    crate::RuntimeDiagnosticErrorClass::INHERITED_PARTICIPANT_ACCOUNT_KEY_MISMATCH,
                )),
            ),
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let current_authority = store
            .load_sync_authority_state(&control.scope_id, &control.stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?;
        let (
            received_application,
            sender_mls_signature_key,
            sender_credential_bytes,
            application_payload,
        ) = processed
            .into_received_control_application(control.remote_sequence, control.stream_id.clone());
        if current_authority.is_some() {
            drop(store);
            return Ok(ReceivedControlEnvelopeStep::Settled(
                ReplayAppendOutcome::Rejected,
            ));
        }
        self.host
            .apply_joiner_bootstrap_control_envelope(
                store,
                control,
                payload,
                received_application,
                &sender_mls_signature_key,
                &sender_credential_bytes,
                application_payload.head_attestation.as_ref(),
            )
            .map(ReceivedControlEnvelopeStep::Settled)
    }

    pub fn apply_applied_openmls_control_cursor(
        &self,
        mut store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: ReplayControlEnvelope,
        current_authority: facets_store::StoredSyncAuthorityState,
        author_signing_public_key: &[u8],
    ) -> Result<ReplayAppendOutcome, StoreError> {
        let current_frontier_id = &current_authority.authority.authority_frontier_id;
        if control.authority.authority_frontier_id != *current_frontier_id
            || current_authority.authority.accepted_epoch != control.epoch
            || current_authority.authority.scope_id != control.scope_id
            || current_authority.authority.stream_id != control.stream_id
        {
            return Ok(ReplayAppendOutcome::Rejected);
        }
        let current_sync_authority = self.host.sync_authority_from_new(&NewSyncAuthorityState {
            authority: current_authority.authority.clone(),
        })?;
        let authority_check_envelope =
            replay_control_authority_check_envelope(self.diagnostics, &control)?;
        if evaluate_replay_envelope(
            &current_sync_authority,
            &authority_check_envelope,
            &facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key: author_signing_public_key.to_vec(),
            },
        )
        .is_err()
        {
            return Ok(ReplayAppendOutcome::Rejected);
        }
        store.update_sync_accepted_cursor_sequence(
            &control.scope_id,
            &control.stream_id,
            current_authority.authority.accepted_epoch,
            control.remote_sequence,
        )?;
        drop(store);
        Ok(ReplayAppendOutcome::CursorAdvanced)
    }

    pub fn authorize_runtime_authored_sync_authority_persistence(
        &self,
        store: &mut dyn LocalRuntimeStore,
        current_authority: &facets_store::SyncStreamAuthorityState,
        next_authority: &NewSyncAuthorityState,
    ) -> Result<(), StoreError> {
        ensure_sync_authority_persistence_authorized(
            store,
            current_authority,
            next_authority,
            SyncAuthorityPersistenceAuthorization::RuntimeAuthoredTransition,
        )
    }
}

use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::replay_control_authority_check_envelope;

pub trait ControlCourierReceiveHost {
    fn apply_applied_openmls_control_cursor(
        &self,
        store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        current_authority: facets_store::StoredSyncAuthorityState,
        author_signing_public_key: &[u8],
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>;
    fn apply_received_openmls_control_envelope(
        &self,
        control: facets_sync::ReplayControlEnvelope,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<ReceivedControlEnvelopeStep, facets_store::StoreError>;
}
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::{
    CourierLogicalSelector, CourierOrderingPhase, CourierOuterLaneRule, CourierReceiverEntry,
    CourierRegisteredReceiver, CourierStreamDescriptor, COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
pub fn register_control_courier_receiver<H: ControlCourierReceiveHost, P>(
    entries: &mut Vec<CourierRegisteredReceiver<H, P>>,
) {
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "runtime-control",
            selector: CourierLogicalSelector::Control,
            envelope_kinds: &[facets_crypto::EnvelopeKind::Control],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::BeforeMlsOpen,
            precedence: 0,
        },
        receiver: CourierReceiverEntry::GuardTakingControl {
            already_applied: H::apply_applied_openmls_control_cursor,
            received: H::apply_received_openmls_control_envelope,
        },
    });
}
