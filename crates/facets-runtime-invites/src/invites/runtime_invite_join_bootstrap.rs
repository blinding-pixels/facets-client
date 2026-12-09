use super::claim_processing::{
    claimed_invite_authority_material_matches, invite_relay_reason_from_cloud_config_error,
    ClaimedInviteProcessingCandidate,
};
use super::grant_provenance::member_return_request_already_applied;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::SecurityFailure;
use facets_store::{InviteState, SpaceGrantState, StoreError};
use facets_sync::{ScopeId, SpaceId};

const MAX_COMPLETED_INVITE_ACKNOWLEDGEMENTS_PER_PASS: usize = 1;

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(super) fn persist_expected_joiner_bootstrap_control_event_id(
        &self,
        invite_id: &str,
        expected_event_id: &str,
    ) -> Result<(), SecurityFailure> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        store
            .set_invite_expected_joiner_bootstrap_control_event_id(invite_id, expected_event_id)
            .map(|_| ())
            .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable))
    }
}

fn joiner_bootstrap_openmls_replay_guard_for_space(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    space_id: &facets_sync::SpaceId,
    expected_participant_id: &str,
    keying: facets_crypto::OpenMlsPersistedEpoch,
    expected_control_epoch: u64,
) -> Result<crate::OpenMlsReplayFallbackGuard, crate::RuntimeSyncStartError> {
    facets_runtime_foundation::runtime_foundation::sync_cycle_contracts::validate_openmls_replay_guard_locator(
        diagnostics,
        &keying,
        &facets_sync::ScopeId::for_space(space_id),
        facets_sync::SPACE_AUTHORITY_STREAM_ID,
        expected_control_epoch,
    )?;
    if expected_participant_id.trim().is_empty() {
        return Err(crate::RuntimeSyncStartError::SpaceGrantMismatch);
    }
    Ok(crate::OpenMlsReplayFallbackGuard)
}

struct RecipientJoinCandidate {
    space_id: facets_sync::SpaceId,
    account_subject: String,
    participant_id: String,
    device_id: String,
    device_binding_id: String,
    key_package_sha256: String,
    accepted_epoch: u64,
    space_device_label: String,
    member_registration: Option<facets_sync::SpaceMemberKeyRegistrationRequest>,
    invite_id: Option<String>,
}

pub(crate) fn invite_member_key_registration(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &mut dyn crate::LocalRuntimeStore,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
    invite_id: &str,
) -> Result<Option<facets_sync::SpaceMemberKeyRegistrationRequest>, facets_store::StoreError> {
    let Some(material) = store.load_delivered_invite_relay_material(invite_id)? else {
        return Ok(None);
    };
    let package = facets_crypto::parse_delivered_invite_envelope_package(&material.package_bytes)
        .inspect_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::INVITES_JOIN_REGISTRATION_PACKAGE_PARSE,
                crate::RuntimeDiagnosticErrorClass::invites_join_registration_package_diagnostic_class(
                    *error,
                ),
                false,
            );
        })
        .map_err(facets_store::StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial)?;
    let registration_token =
        <[u8; facets_crypto::SPACE_MEMBER_REGISTRATION_TOKEN_BYTES]>::try_from(
            package.member_registration_token.as_slice(),
        )
        .map_err(|std::array::TryFromSliceError { .. }| {
            facets_store::StoreError::InvalidInviteAdmissionState {
                cause: facets_store::StoreInviteAdmissionCause::Direct,
            }
        })?;
    let member_key_generation = facets_crypto::invited_space_member_key_generation(
        &registration_token,
    )
    .ok_or(facets_store::StoreError::InvalidInviteAdmissionState {
        cause: facets_store::StoreInviteAdmissionCause::Direct,
    })?;
    store.save_space_member_key_generation(
        vault_id,
        space_id,
        member_key_generation,
        facets_clock_entropy::positive_unix_time_ms().ok_or(
            facets_store::StoreError::InvalidInviteAdmissionState {
                cause: facets_store::StoreInviteAdmissionCause::Direct,
            },
        )?,
    )?;
    Ok(Some(facets_sync::SpaceMemberKeyRegistrationRequest {
        registration_token,
    }))
}

enum RecipientJoinCandidateOutcome {
    Processed,
    WelcomeNotAddressed,
    SpaceClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecipientInviteJoinCompletion {
    NotApplied,
    MissingDerivedStreams,
    PendingBaselineInstallation,
    Complete,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub async fn process_recipient_claimed_invite_joins_from_configured_relay_async(
        &self,
        now_unix_ms: u64,
    ) -> RuntimeCommandReport {
        let candidates = match self.recipient_claimed_invite_join_candidates(now_unix_ms) {
            Ok(candidates) => candidates,
            Err(report) => return report,
        };
        let configured = self.host.configured_cloud_relay_config_with_fence().await;
        if candidates.is_empty() {
            if let Ok(configured) = configured {
                if let Err(error) = facets_sync::run_blocking_in_place(|| {
                    self.acknowledge_completed_recipient_invite_envelopes_from_configured_relay(
                        configured.relay_config,
                        configured.cloud_session_fence,
                        now_unix_ms,
                    )
                }) {
                    self.record_recipient_join_local_failure(
                        crate::RuntimeDiagnosticStage::ENVELOPE_ACKNOWLEDGE,
                        { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ENVELOPE_ACKNOWLEDGE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                    );
                    return RuntimeCommandReport::unavailable(
                        self.authority.state(),
                        invitee_join_fresh_rejoin_error_reason(error),
                    );
                }
            }
            return RuntimeCommandReport::applied(self.authority.state());
        }
        let configured = match configured {
            Ok(config) => config,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    invite_relay_reason_from_cloud_config_error(error).diagnostic_class(),
                )
            }
        };
        let acknowledgement_config = configured.relay_config.clone();
        let acknowledgement_fence = configured.cloud_session_fence.clone();
        let relay = match self
            .host
            .configured_relay_http_client(configured.relay_config)
        {
            Ok(client) => client,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                );
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                );
            }
        };
        let mut relay = crate::CloudSessionFencedTransport::new(
            self.cloud_session_authority,
            configured.cloud_session_fence,
            relay,
        );
        let report = self
            .process_recipient_claimed_invite_join_candidates_with_transport_async(
                candidates, &mut relay,
            )
            .await;
        let acknowledged = facets_sync::run_blocking_in_place(|| {
            self.acknowledge_completed_recipient_invite_envelopes_from_configured_relay(
                acknowledgement_config,
                acknowledgement_fence,
                now_unix_ms,
            )
        });
        report_with_acknowledgement_failure(
            self.diagnostics,
            self.authority.state(),
            report,
            acknowledged,
        )
    }

    pub async fn process_recipient_claimed_invite_joins_with_transport_async<T>(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> RuntimeCommandReport
    where
        T: crate::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        let candidates = match self.recipient_claimed_invite_join_candidates(now_unix_ms) {
            Ok(candidates) => candidates,
            Err(report) => return report,
        };
        self.process_recipient_claimed_invite_join_candidates_with_transport_async(
            candidates, transport,
        )
        .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn process_recipient_claimed_invite_joins_with_transports_async<T, A>(
        &self,
        transport: &mut T,
        acknowledgement_transport: &mut A,
        now_unix_ms: u64,
    ) -> RuntimeCommandReport
    where
        T: crate::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
        A: crate::InvitePackageRelayTransport + ?Sized,
        A::Error: crate::InvitePackageRelayFailure,
    {
        let report = self
            .process_recipient_claimed_invite_joins_with_transport_async(transport, now_unix_ms)
            .await;
        let acknowledged = self.acknowledge_completed_recipient_invite_envelopes_with_transport(
            acknowledgement_transport,
            now_unix_ms,
        );
        report_with_acknowledgement_failure(
            self.diagnostics,
            self.authority.state(),
            report,
            acknowledged,
        )
    }

    async fn process_recipient_claimed_invite_join_candidates_with_transport_async<T>(
        &self,
        candidates: Vec<RecipientJoinCandidate>,
        transport: &mut T,
    ) -> RuntimeCommandReport
    where
        T: crate::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        const MAX_RECIPIENT_JOIN_CANDIDATES_PER_TICK: usize = 4;
        let mut admission_pending = false;
        for candidate in candidates
            .into_iter()
            .take(MAX_RECIPIENT_JOIN_CANDIDATES_PER_TICK)
        {
            match self
                .process_recipient_claimed_invite_join_candidate_with_transport_async(
                    candidate, transport,
                )
                .await
            {
                Ok(RecipientJoinCandidateOutcome::Processed) => {}
                Ok(RecipientJoinCandidateOutcome::WelcomeNotAddressed) => {}
                Ok(RecipientJoinCandidateOutcome::SpaceClosed) => {}
                Err(crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING) => {
                    admission_pending = true
                }
                Err(reason) => {
                    return RuntimeCommandReport::unavailable(self.authority.state(), reason)
                }
            }
        }
        if admission_pending {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING,
            )
        } else {
            RuntimeCommandReport::applied(self.authority.state())
        }
    }

    async fn process_recipient_claimed_invite_join_candidate_with_transport_async<T>(
        &self,
        candidate: RecipientJoinCandidate,
        transport: &mut T,
    ) -> Result<RecipientJoinCandidateOutcome, crate::RuntimeDiagnosticErrorClass>
    where
        T: crate::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        self.store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_recipient_join_main_store_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .ensure_space_not_closed(&candidate.space_id)
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                invitee_join_keying_error_reason(error)
            })?;
        let stream_id = facets_sync::SPACE_AUTHORITY_STREAM_ID;
        let key_package_sha256 = candidate.key_package_sha256;
        if self
            .load_joiner_bootstrap_keying_epoch(
                &candidate.space_id,
                candidate.accepted_epoch,
                &key_package_sha256,
            )
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::KEYING_PROBE,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_PROBE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                invitee_join_keying_error_reason(error)
            })?
            .is_none()
        {
            let read = crate::AsyncMlsArtifactReadTransport::read_mls_artifacts_for_device_async(
                transport,
                facets_sync::ReadMlsArtifactsForDeviceRequest {
                    scope_id: ScopeId::for_space(&SpaceId::from(candidate.space_id.as_str()))
                        .into_string()
                        .into(),
                    stream_id: stream_id.to_string(),
                    target_device_id: candidate.space_device_label.clone(),
                    since_epoch_exclusive: Some(candidate.accepted_epoch),
                    member_registration: candidate.member_registration.clone(),
                },
            )
            .await;
            let mut response = match read {
                Ok(response) => response,
                Err(error) => {
                    self.host.record_runtime_relay_failure(
                        "recipient-invite-join",
                        crate::RuntimeDiagnosticStage::MLS_ARTIFACT_READ,
                        &error,
                    );
                    if error.is_scope_closed() && candidate.member_registration.is_some() {
                        if let Some(invite_id) = candidate.invite_id.as_deref() {
                            return self
                                .settle_recipient_invite_space_closed(invite_id, &candidate.space_id);
                        }
                    }
                    return Err(if error.is_scope_denied() {
                        crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING
                    } else {
                        crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE
                    });
                }
            };
            if let Some(invite_id) = candidate.invite_id.as_deref() {
                if let Some(welcome) = self.open_sealed_admission_welcome(invite_id)? {
                    response.artifacts.push(facets_sync::StoredMlsArtifact {
                        kind: facets_sync::MlsArtifactKind::Welcome,
                        epoch: welcome.epoch,
                        target_device_id: Some(candidate.space_device_label.clone()),
                        payload: serde_json::to_vec(&facets_sync::MlsWelcomeArtifactPayload {
                            welcome_bytes: welcome.welcome_bytes,
                        })
                        .map_err(|_| crate::RuntimeDiagnosticErrorClass::INVITE_INVALID)?,
                        removal_manifest: None,
                    });
                }
            }
            let report = match self.host.process_joiner_welcome_mls_artifacts_response_for_candidate(
                    &candidate.space_id, &candidate.account_subject,
                    &candidate.participant_id,
                    &candidate.device_id,
                    &candidate.device_binding_id,
                    &key_package_sha256,
                    response,
                )
                .map_err(|error| {
                    self.record_recipient_join_local_failure(
                        crate::RuntimeDiagnosticStage::WELCOME_PROCESSING,
                        error.diagnostic_class(),
                    );
                    invitee_join_mls_artifact_error_reason(error)
                })?
            {
                facets_runtime_foundation::runtime_foundation::mls_artifact_read_contracts::JoinerWelcomeMlsArtifactsOutcome::Processed(report) => report,
                facets_runtime_foundation::runtime_foundation::mls_artifact_read_contracts::JoinerWelcomeMlsArtifactsOutcome::WelcomeNotAddressed(_) => {
                    self.diagnostics.record_runtime_operation_error(
                        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                            "recipient-invite-join",
                            crate::RuntimeDiagnosticStage::WELCOME_PROCESSING,
                            crate::RuntimeDiagnosticErrorClass::WELCOME_NOT_ADDRESSED,
                            false,
                        ),
                    );
                    return Ok(
                        RecipientJoinCandidateOutcome::WelcomeNotAddressed,
                    );
                }
            };
            if report.welcomes_processed == 0
                && self
                    .load_joiner_bootstrap_keying_epoch(
                        &candidate.space_id,
                        candidate.accepted_epoch,
                        &key_package_sha256,
                    )
                    .map_err(|error| {
                        self.record_recipient_join_local_failure(
                            crate::RuntimeDiagnosticStage::KEYING_PROBE,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_PROBE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                        );
                        invitee_join_keying_error_reason(error)
                    })?
                    .is_none()
            {
                return Ok(RecipientJoinCandidateOutcome::Processed);
            }
        }
        let keying = match self
            .load_joiner_bootstrap_keying_epoch(
                &candidate.space_id,
                candidate.accepted_epoch,
                &key_package_sha256,
            )
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::KEYING_LOAD,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_LOAD, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                invitee_join_keying_error_reason(error)
            })? {
            Some(keying) => keying,
            None => return Ok(RecipientJoinCandidateOutcome::Processed),
        };
        self.store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_recipient_join_main_store_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .ensure_space_not_closed(&candidate.space_id)
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                invitee_join_keying_error_reason(error)
            })?;
        self.mark_installed_welcome_key_package_relay_consumed(&key_package_sha256)?;
        let control_epoch = keying.epoch;
        let replay_fallback_guard = joiner_bootstrap_openmls_replay_guard_for_space(
            self.diagnostics,
            &candidate.space_id,
            &candidate.participant_id,
            keying,
            control_epoch,
        )
        .map_err(|error| {
            self.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::KEYING_LOAD,
                error.diagnostic_class(),
            );
            error.diagnostic_class()
        })?;
        let replay = self
            .host
            .replay_joiner_authority_bootstrap_control_async(
                transport,
                &replay_fallback_guard,
                facets_sync::ReplayApplyConfig {
                    scope_id: ScopeId::for_space(&SpaceId::from(candidate.space_id.as_str())),
                    stream_id: stream_id.to_string(),
                    accepted_epoch: control_epoch,
                    after_sequence: Some(0),
                    limit: None,
                    authority: None,
                    device_label: Some(candidate.space_device_label.clone()),
                    relay_head: facets_sync::RelayHeadAccess::Served,
                },
            )
            .await;
        match replay {
            Ok(facets_runtime_foundation::JoinerBootstrapControlOutcome::Applied { .. }) => {
                self.host.note_remote_change_pending_presentation();
                Ok(RecipientJoinCandidateOutcome::Processed)
            }
            Ok(facets_runtime_foundation::JoinerBootstrapControlOutcome::DerivedStreamEnrollmentFailed(error)) => {
                Err(invitee_join_stream_enrollment_error_reason(error))
            }
            Ok(facets_runtime_foundation::JoinerBootstrapControlOutcome::AdmissionControlPending {
                ..
            }) => Ok(RecipientJoinCandidateOutcome::Processed),
            Ok(
                facets_runtime_foundation::JoinerBootstrapControlOutcome::InheritedParticipantAssertionPending,
            ) => {
                self.diagnostics.record_runtime_local_failure(
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::AUTHORITY_REPLAY,
                    crate::RuntimeDiagnosticErrorClass::INHERITED_PARTICIPANT_ASSERTION_UNAVAILABLE,
                    true,
                );
                Ok(RecipientJoinCandidateOutcome::Processed)
            }
            Ok(facets_runtime_foundation::JoinerBootstrapControlOutcome::Refused) => {
                self.record_recipient_join_local_failure(crate::RuntimeDiagnosticStage::AUTHORITY_REPLAY, crate::RuntimeDiagnosticErrorClass::CONTROL_NOT_APPLIED);
                Err(crate::RuntimeDiagnosticErrorClass::INVITE_INVALID)
            }
            Err(facets_sync::ReplayApplyError::Transport(error)) => {
                self.host.record_runtime_relay_failure(
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::AUTHORITY_REPLAY,
                    &error,
                );
                Err(crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE)
            }
            Err(facets_sync::ReplayApplyError::Sink(crate::RuntimeStoreAccessError::Store(
                facets_store::StoreError::RelayHistoryReplaced,
            ))) => Err(crate::RuntimeDiagnosticErrorClass::SYNC_HISTORY_REPLACED),
            Err(facets_sync::ReplayApplyError::Sink(error)) => {
                let (reason, diagnostic) = match &error {
                    crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Locked,
                    } => (
                        crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
                        crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
                    ),
                    crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Error,
                    } => (
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
                    ),
                    crate::RuntimeStoreAccessError::SyncGateFailed {
                        reason: gate @ crate::SyncGateRefusal::SyncScopeBusy,
                        ..
                    } => (
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                        gate.diagnostic_class(),
                    ),
                    _ => (
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK, &error); error.diagnostic_class() },
                    ),
                };
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::AUTHORITY_BOOTSTRAP_PERSIST,
                    diagnostic,
                );
                Err(reason)
            }
            Err(facets_sync::ReplayApplyError::HistoryReplaced) => Err(crate::RuntimeDiagnosticErrorClass::SYNC_HISTORY_REPLACED),
            Err(facets_sync::ReplayApplyError::NumericRange) => Err(crate::RuntimeDiagnosticErrorClass::INVITE_INVALID),
        }
    }

    fn mark_installed_welcome_key_package_relay_consumed(
        &self,
        key_package_sha256: &str,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            }
        })?;
        let state = match store.load_openmls_key_package_state(key_package_sha256) {
            Ok(state) => state,
            Err(error) => {
                drop(store);
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                return Err(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE);
            }
        };
        let Some(state) = state else {
            drop(store);
            self.record_missing_installed_welcome_key_package_state();
            return Ok(());
        };
        if state.published_at_unix_ms.is_none() || state.relay_consumed_at_unix_ms.is_some() {
            return Ok(());
        }
        let consumed = store.mark_key_package_state_relay_consumed(key_package_sha256);
        drop(store);
        consumed.map_err(|error| {
            self.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD,
                { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
            );
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        })
    }

    fn settle_recipient_invite_space_closed(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<RecipientJoinCandidateOutcome, crate::RuntimeDiagnosticErrorClass> {
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING)?;
        let settled = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_recipient_join_main_store_failure(
                    crate::RuntimeDiagnosticStage::INVITE_SPACE_CLOSED_SETTLEMENT,
                    error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .settle_recipient_invite_ended(invite_id, facets_store::InviteState::SpaceClosed, now_unix_ms)
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::INVITE_SPACE_CLOSED_SETTLEMENT,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_SPACE_CLOSED_SETTLEMENT, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                );
                invitee_join_keying_error_reason(error)
            })?;
        if settled {
            self.host
                .background_enqueue_invite_space_closed_notification(invite_id, space_id);
        }
        Ok(RecipientJoinCandidateOutcome::SpaceClosed)
    }

    pub fn record_recipient_join_local_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "recipient-invite-join",
            stage,
            error_class,
            false,
        );
    }

    fn record_missing_installed_welcome_key_package_state(&self) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::POOL_CONSUMPTION_RECORD,
                crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID,
                false,
            ),
        );
    }

    fn load_joiner_bootstrap_keying_epoch(
        &self,
        space_id: &facets_sync::SpaceId,
        issued_epoch: u64,
        key_package_sha256: &str,
    ) -> Result<Option<facets_crypto::OpenMlsPersistedEpoch>, StoreError> {
        let (stored, key_package_state) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let stored = store.load_latest_sync_keying_epoch(
                &facets_sync::ScopeId::for_space(space_id),
                facets_sync::SPACE_AUTHORITY_STREAM_ID,
            )?;
            let key_package_state = store.load_openmls_key_package_state(key_package_sha256)?;
            (stored, key_package_state)
        };
        let Some(stored) = stored else {
            return Ok(None);
        };
        if stored.epoch.epoch <= issued_epoch {
            return Err(StoreError::InvalidKeyingState);
        }
        let Some(key_package_state) = key_package_state else {
            return Err(StoreError::InvalidKeyingState);
        };
        let installed_hpke = facets_crypto::openmls_own_leaf_hpke_public_key(&stored.epoch)
            .map_err(|error| {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                );
                join_candidate_key_binding_error(error)
            })?;
        let candidate_hpke = facets_crypto::openmls_key_package_leaf_hpke_public_key(
            &key_package_state.key_package_bytes,
        )
        .map_err(|error| {
            self.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::CANDIDATE,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            );
            join_candidate_key_binding_error(error)
        })?;
        Ok((installed_hpke == candidate_hpke).then_some(stored.epoch))
    }

    fn recipient_claimed_invite_join_candidates(
        &self,
        now_unix_ms: u64,
    ) -> Result<Vec<RecipientJoinCandidate>, RuntimeCommandReport> {
        if let Err(reason) = recipient_invitee_join_state_reason(self.authority.state()) {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                reason,
            ));
        }
        self.host.note_claimed_invite_join_attempt(now_unix_ms);
        let state = self.authority.state();
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| RuntimeCommandReport::unavailable(state, error.diagnostic_class()))?;
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return Err(RuntimeCommandReport::unavailable(
                state,
                error.diagnostic_class(),
            ));
        }
        let context = self.host.current_context().map_err(|error| {
            RuntimeCommandReport::unavailable(state, error.security_failure_diagnostic_class())
        })?;
        let current_device_id = self
            .host
            .current_local_device_id_for_state(&binding.account_id, state)
            .map_err(|error| {
                RuntimeCommandReport::unavailable(state, {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::CANDIDATE,
                        &error,
                    );
                    error.diagnostic_class()
                })
            })?;

        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_recipient_join_main_store_failure(
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    error,
                );
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            })?;
        let summaries = store
            .load_claimed_invite_authority_summaries_for_recipient_account(&binding.account_id)
            .map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    error,
                )
            })?;
        let mut candidates = Vec::new();
        let mut fresh_rejoin_diagnostics = Vec::new();
        let mut skipped_stale_candidate = false;
        for summary in summaries {
            if !claimed_invite_summary_targets_current_device(
                &summary,
                &binding.account_id,
                &current_device_id,
                &context.device_binding_id,
                now_unix_ms,
            ) {
                continue;
            }
            let candidate = claimed_processing_candidate_from_summary(&summary);
            match recipient_invite_join_completion(
                store.as_mut(),
                &binding.vault_id,
                summary.accepted_epoch,
                &candidate,
            )
            .map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                )
            })? {
                RecipientInviteJoinCompletion::Complete => {
                    continue;
                }
                RecipientInviteJoinCompletion::PendingBaselineInstallation => {
                    continue;
                }
                RecipientInviteJoinCompletion::MissingDerivedStreams => {}
                RecipientInviteJoinCompletion::NotApplied => {
                    if space_has_active_admission_for_current_device(
                        store.as_mut(),
                        &summary.space_id,
                        &binding.account_id,
                        &context.device_binding_id,
                    )
                    .map_err(|error| {
                        self.recipient_join_store_report(
                            state,
                            crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                            error,
                        )
                    })? {
                        skipped_stale_candidate = true;
                        continue;
                    }
                    if store
                        .load_sync_authority_state(
                            &facets_sync::ScopeId::for_space(&summary.space_id),
                            facets_sync::SPACE_AUTHORITY_STREAM_ID,
                        ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                        .map_err(|error| {
                            self.recipient_join_store_report(
                                state,
                                crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                                error,
                            )
                        })?
                        .is_some()
                    {
                        drop(store);
                        if let Err(error) = self.host.cleanup_file_plaintext_for_scope(
                            Some(&facets_sync::ScopeId::for_space(&summary.space_id)),
                            facets_store::FileAuthorityState::WorkspaceGrantRevoked,
                            "membership-self-removed",
                        ) {
                            self.record_recipient_join_local_failure(
                                crate::RuntimeDiagnosticStage::FRESH_REJOIN_RESET,
                                error.diagnostic_class(),
                            );
                            return Err(RuntimeCommandReport::unavailable(
                                state,
                                error.diagnostic_class(),
                            ));
                        }
                        store = self
                            .store
                            .main_store_handle_lock_or_record_failure(self.diagnostics)
                            .map_err(|error| {
                                self.record_recipient_join_main_store_failure(
                                    crate::RuntimeDiagnosticStage::FRESH_REJOIN_RESET,
                                    error,
                                );
                                RuntimeCommandReport::unavailable(
                                    state,
                                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                )
                            })?;
                        let reset = match facets_runtime_foundation::membership_policy::MembershipLifecycle::prepare_recipient_fresh_rejoin(
                                store.as_mut(),
                                binding.vault_id.clone(),
                                summary.invite_id.clone(),
                            ) {
                            Ok(reset) => reset,
                            Err(error) => {
                                drop(store);
                                self.record_recipient_join_local_failure(
                                    crate::RuntimeDiagnosticStage::FRESH_REJOIN_RESET,
                                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::FRESH_REJOIN_RESET, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                                );
                                return Err(RuntimeCommandReport::unavailable(
                                    state,
                                    invitee_join_fresh_rejoin_error_reason(error),
                                ));
                            }
                        };
                        self.host
                            .background_note_space_local_work_retracted(summary.space_id.clone());
                        fresh_rejoin_diagnostics.push(fresh_rejoin_document_lane_diagnostic(reset));
                    }
                }
            }
            let invite = store
                .load_invite_authority_record(&summary.invite_id)
                .map_err(|error| {
                    self.recipient_join_store_report(
                        state,
                        crate::RuntimeDiagnosticStage::CANDIDATE,
                        error,
                    )
                })?
                .ok_or(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
                ))?;
            let participant_id = invite.claimed_by_participant_id.clone().ok_or(
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                ),
            )?;
            let device_id =
                invite
                    .claimed_by_device_id
                    .clone()
                    .ok_or(RuntimeCommandReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    ))?;
            let device_binding_id = invite.claimed_by_device_binding_id.clone().ok_or(
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                ),
            )?;
            let account_subject = invite
                .intended_recipient_binding
                .account_subject
                .clone()
                .ok_or(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                ))?;
            let key_package_sha256 = joined_welcome_key_package_identity(&invite)
                .map_err(|reason| RuntimeCommandReport::unavailable(state, reason))?;
            let member_registration = invite_member_key_registration(
                self.diagnostics.as_ref(),
                store.as_mut(),
                &binding.vault_id,
                &invite.space_id,
                &summary.invite_id,
            )
            .map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    error,
                )
            })?;
            let space_device_label = member_registration
                .as_ref()
                .and_then(|registration| {
                    facets_crypto::invited_space_device_label(
                        &registration.registration_token,
                        &device_binding_id,
                    )
                })
                .ok_or(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                ))?;
            candidates.push(RecipientJoinCandidate {
                space_id: invite.space_id,
                account_subject,
                participant_id,
                device_id,
                device_binding_id,
                key_package_sha256,
                accepted_epoch: invite.accepted_epoch,
                space_device_label,
                member_registration,
                invite_id: Some(summary.invite_id.clone()),
            });
        }
        let member_return_requests = store
            .load_pending_member_return_requests_for_device(
                &binding.account_id,
                &context.device_binding_id,
                now_unix_ms,
            )
            .map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    error,
                )
            })?;
        for request in member_return_requests {
            if space_has_active_admission_for_current_device(
                store.as_mut(),
                &request.space_id,
                &binding.account_id,
                &context.device_binding_id,
            )
            .map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                )
            })? {
                continue;
            }
            if member_return_request_already_applied(store.as_mut(), &request).map_err(|error| {
                self.recipient_join_store_report(
                    state,
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                )
            })? {
                continue;
            }
            let identity = match facets_crypto::unverified_identity_from_openmls_key_package(
                &request.key_package_bytes,
            ) {
                Ok(identity) => identity,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_JOIN_CANDIDATE_KEY_PACKAGE,facets_runtime_foundation::EnvelopeFailureSite::InvitesEnvelopeCrypto.class(facets_runtime_foundation::EnvelopeShapeFailureSite::InvitesEnvelopeCryptoInvalidEnvelopeShape, None, &error),false);
                    self.record_recipient_join_local_failure(
                        crate::RuntimeDiagnosticStage::CANDIDATE,
                        crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID,
                    );
                    return Err(RuntimeCommandReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                    ));
                }
            };
            if identity.account_id != binding.account_id {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH,
                );
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                ));
            }
            if identity.device_id != current_device_id
                || identity.device_binding_id != context.device_binding_id
            {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DEVICE_MISMATCH,
                );
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                ));
            }
            if identity.mls_leaf_signing_public_key != request.new_device_signing_public_key {
                self.record_recipient_join_local_failure(
                    crate::RuntimeDiagnosticStage::CANDIDATE,
                    crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID,
                );
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                ));
            }
            candidates.push(RecipientJoinCandidate {
                space_id: request.space_id,
                account_subject: request.requesting_account_subject,
                participant_id: identity.participant_id,
                device_id: identity.device_id,
                device_binding_id: request.new_device_binding_id,
                key_package_sha256: facets_crypto::mls_key_package_sha256_hex(
                    &request.key_package_bytes,
                ),
                accepted_epoch: request.accepted_epoch,
                space_device_label: request.new_device_id.clone(),
                member_registration: None,
                invite_id: None,
            });
        }
        drop(store);
        if skipped_stale_candidate {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
                    crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_ALREADY_ACTIVE,
                    false,
                ),
            );
        }
        if !fresh_rejoin_diagnostics.is_empty() {
            self.diagnostics.clear_runtime_document_lane_states();
        }
        for diagnostic in fresh_rejoin_diagnostics {
            self.diagnostics.record_runtime_document_lane(diagnostic);
        }
        Ok(candidates)
    }

    fn recipient_join_store_report(
        &self,
        state: LocalRuntimeState,
        stage: crate::RuntimeDiagnosticStage,
        error: StoreError,
    ) -> RuntimeCommandReport {
        self.record_recipient_join_local_failure(stage, { self.diagnostics.record_store_error_causes(stage, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) });
        RuntimeCommandReport::unavailable(state, invitee_join_keying_error_reason(error))
    }

    fn record_recipient_join_main_store_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: crate::bootstrap::main_store_access::MainStoreAccessError,
    ) {
        let error = crate::RuntimeStoreAccessError::from(error);
        self.record_recipient_join_local_failure(stage, {
            self.diagnostics
                .record_store_access_error_causes(stage, &error);
            crate::runtime_sync_access_error_class(&error)
        });
    }

    pub fn recipient_claimed_invite_join_attention_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, crate::RuntimeDiagnosticErrorClass> {
        if recipient_invitee_join_state_reason(self.authority.state()).is_err() {
            return Ok(None);
        }
        let last_attempt = self.host.claimed_invite_join_last_attempt();
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(crate::RuntimeSyncStartError::AccountBindingRequired) => return Ok(None),
            Err(error) => {
                return Err(self.claimed_invite_join_attention_unavailable(error.diagnostic_class()))
            }
        };
        let context = match self.host.current_context() {
            Ok(context) => context,
            Err(failure) => {
                return Err(self.claimed_invite_join_attention_unavailable(
                    failure.security_failure_diagnostic_class(),
                ))
            }
        };
        let current_device_id = match self
            .host
            .current_local_device_id_for_state(&binding.account_id, self.authority.state())
        {
            Ok(device_id) => device_id,
            Err(error) => {
                return Err(self.claimed_invite_join_attention_unavailable({
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                        &error,
                    );
                    error.diagnostic_class()
                }))
            }
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(self.claimed_invite_join_attention_unavailable(
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            ));
        };
        let summaries = match store
            .load_claimed_invite_authority_summaries_for_recipient_account(&binding.account_id)
        {
            Ok(summaries) => summaries,
            Err(error) => {
                drop(store);
                return Err(self.claimed_invite_join_attention_unavailable({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                }));
            }
        };
        let mut next_attention: Option<u64> = None;
        let mut completion_error_class = None;
        for summary in summaries {
            if !claimed_invite_summary_targets_current_device(
                &summary,
                &binding.account_id,
                &current_device_id,
                &context.device_binding_id,
                now_unix_ms,
            ) {
                continue;
            }
            let candidate = claimed_processing_candidate_from_summary(&summary);
            match recipient_invite_join_completion(
                store.as_mut(),
                &binding.vault_id,
                summary.accepted_epoch,
                &candidate,
            ) {
                Ok(RecipientInviteJoinCompletion::Complete) => continue,
                Ok(_) => {}
                Err(error) => {
                    completion_error_class = Some({
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                            &error,
                        );
                        crate::runtime_sync_store_error_class(&error)
                    });
                }
            }
            let deadline = last_attempt.map_or(now_unix_ms, |attempt| {
                attempt.saturating_add(recipient_invite_join_retry_interval_ms(
                    summary.claimed_at_unix_ms,
                    attempt,
                ))
            });
            next_attention = Some(next_attention.map_or(deadline, |current| current.min(deadline)));
        }
        match store.load_pending_member_return_requests_for_device(
            &binding.account_id,
            &context.device_binding_id,
            now_unix_ms,
        ) {
            Ok(requests) => {
                for request in requests {
                    match space_has_active_admission_for_current_device(
                        store.as_mut(),
                        &request.space_id,
                        &binding.account_id,
                        &context.device_binding_id,
                    ) {
                        Ok(true) => continue,
                        Ok(false) => {
                            match member_return_request_already_applied(store.as_mut(), &request) {
                                Ok(true) => continue,
                                Ok(false) => {}
                                Err(error) => {
                                    completion_error_class = Some({
                                        self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION, &error);
                                        crate::runtime_sync_store_error_class(&error)
                                    });
                                    continue;
                                }
                            }
                            let deadline = last_attempt.map_or(now_unix_ms, |attempt| {
                                attempt.saturating_add(recipient_invite_join_retry_interval_ms(
                                    Some(request.created_at_unix_ms),
                                    attempt,
                                ))
                            });
                            next_attention = Some(
                                next_attention.map_or(deadline, |current| current.min(deadline)),
                            );
                        }
                        Err(error) => {
                            completion_error_class = Some({
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                                    &error,
                                );
                                crate::runtime_sync_store_error_class(&error)
                            });
                        }
                    }
                }
            }
            Err(error) => {
                completion_error_class = Some({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                });
            }
        }
        drop(store);
        match self.host.next_invite_space_read_wait_unix_ms(now_unix_ms) {
            Ok(Some(deadline)) => {
                next_attention =
                    Some(next_attention.map_or(deadline, |current| current.min(deadline)));
            }
            Ok(None) => {}
            Err(error) => {
                completion_error_class = Some({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                });
            }
        }
        if self
            .completed_recipient_invite_envelope_ids(now_unix_ms)
            .is_ok_and(|invite_ids| !invite_ids.is_empty())
        {
            next_attention = Some(next_attention.map_or(now_unix_ms, |at| at.min(now_unix_ms)));
        }
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(self.claimed_invite_join_attention_unavailable(
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            ));
        };
        if let Err(error) = store.schedule_recipient_join_poll(next_attention) {
            completion_error_class = Some({
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                    &error,
                );
                crate::runtime_sync_store_error_class(&error)
            });
        }
        drop(store);
        if let Some(error_class) = completion_error_class {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                    error_class,
                ),
            );
        }
        Ok(next_attention)
    }

    pub fn claimed_invite_join_attention_or_retry(&self, now_unix_ms: u64) -> Option<u64> {
        match self.recipient_claimed_invite_join_attention_unix_ms(now_unix_ms) {
            Ok(attention) => attention,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_JOIN_ATTENTION_RETRY,
                    error,
                    false,
                );
                Some(now_unix_ms.saturating_add(RECIPIENT_INVITE_JOIN_MIN_RETRY_ATTENTION_MS))
            }
        }
    }

    fn claimed_invite_join_attention_unavailable(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) -> crate::RuntimeDiagnosticErrorClass {
        self.diagnostics.record_runtime_local_failure(
            "recipient-invite-join",
            crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_ATTENTION,
            error_class,
            true,
        );
        error_class
    }

    fn acknowledge_completed_recipient_invite_envelopes_from_configured_relay(
        &self,
        config: facets_sync::RelayClientConfig,
        fence: crate::RuntimeCloudSessionRequestFence,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        let Ok(client) = self.host.configured_invite_relay_http_client(config) else {
            return Ok(());
        };
        let mut transport = crate::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            fence,
            client,
        );
        self.acknowledge_completed_recipient_invite_envelopes_with_transport(
            &mut transport,
            now_unix_ms,
        )
    }

    fn acknowledge_completed_recipient_invite_envelopes_with_transport<
        T: crate::InvitePackageRelayTransport + ?Sized,
    >(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let Ok(invite_ids) = self.completed_recipient_invite_envelope_ids(now_unix_ms) else {
            return Ok(());
        };
        let invite_ids = self.host.rotate_completed_invite_acknowledgements(
            invite_ids,
            MAX_COMPLETED_INVITE_ACKNOWLEDGEMENTS_PER_PASS,
        );
        for invite_id in invite_ids {
            self.acknowledge_durable_invite_envelope(transport, &invite_id, now_unix_ms, true)?;
        }
        Ok(())
    }

    fn completed_recipient_invite_envelope_ids(
        &self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        let binding = match self.authority.lock_account_binding() {
            Ok(binding) => binding
                .clone()
                .ok_or(StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                })?,
            Err(std::sync::PoisonError { .. }) => {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
        };
        let context = match self.host.current_context() {
            Ok(context) => context,
            Err(error) => {
                let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_COMPLETED_JOIN_CONTEXT,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return Err(StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                });
            }
        };
        let current_device_id = match self
            .host
            .current_local_device_id_for_state(&binding.account_id, self.authority.state())
        {
            Ok(device_id) => device_id,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_COMPLETED_JOIN_DEVICE,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
                return Err(StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                });
            }
        };
        let mut store = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(store) => store,
            Err(()) => {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
        };
        let summaries = store
            .load_claimed_invite_authority_summaries_for_recipient_account(&binding.account_id)?;
        let mut invite_ids = Vec::new();
        for summary in summaries {
            if !claimed_invite_summary_targets_current_device(
                &summary,
                &binding.account_id,
                &current_device_id,
                &context.device_binding_id,
                now_unix_ms,
            ) {
                continue;
            }
            let candidate = claimed_processing_candidate_from_summary(&summary);
            if recipient_invite_join_completion(
                store.as_mut(),
                &binding.vault_id,
                summary.accepted_epoch,
                &candidate,
            )? != RecipientInviteJoinCompletion::Complete
            {
                continue;
            }
            let material = store.load_delivered_invite_relay_material(&summary.invite_id)?;
            if material.is_some_and(|material| material.admission_completed_at_unix_ms.is_none()) {
                invite_ids.push(summary.invite_id);
            }
        }
        Ok(invite_ids)
    }
}

fn join_candidate_key_binding_error(_: facets_crypto::EnvelopeCryptoError) -> StoreError {
    StoreError::InvalidKeyingState
}

pub(super) fn space_has_active_admission_for_current_device(
    store: &mut dyn crate::LocalRuntimeStore,
    space_id: &facets_sync::SpaceId,
    account_id: &str,
    device_binding_id: &str,
) -> Result<bool, StoreError> {
    let Some(snapshot) = store.load_space_capability_snapshot(space_id)? else {
        return Ok(false);
    };
    let effective_epoch = snapshot.authority.current_epoch;
    Ok(snapshot.devices.iter().any(|device| {
        device.account_subject == account_id
            && device.device_binding_id == device_binding_id
            && device.device_state == facets_store::SpaceDeviceState::Active
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                device.admitted_at_epoch,
                device.revoked_at_epoch,
                effective_epoch,
            )
            && snapshot.members.iter().any(|member| {
                member.participant_id == device.participant_id
                    && member.account_subject == account_id
                    && member.membership_state == facets_store::SpaceMembershipState::Active
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        member.granted_at_epoch,
                        member.revoked_at_epoch,
                        effective_epoch,
                    )
            })
    }))
}

pub(crate) fn fresh_rejoin_document_lane_diagnostic(
    reset: facets_store::FreshRejoinAdmissionPreparationOutcome,
) -> crate::diagnostics::RuntimeDocumentLaneDiagnostic {
    crate::diagnostics::RuntimeDocumentLaneDiagnostic {
        message_code: "document-fresh-rejoin-reset",
        status: if reset.already_prepared {
            "already-prepared"
        } else {
            "applied"
        },
        error_category: None,
        expected_part_count: None,
        authored_part_count: None,
        receipted_part_count: None,
        fetched_count: None,
        applied_count: None,
        denied_count: None,
        document_count: None,
        outbox_count: None,
        opaque_update_count: None,
        mutation_ledger_count: None,
        search_projection_count: None,
    }
}

const RECIPIENT_INVITE_JOIN_MIN_RETRY_ATTENTION_MS: u64 = 1_000;
const RECIPIENT_INVITE_JOIN_MAX_RETRY_ATTENTION_MS: u64 = 60_000;

fn recipient_invite_join_retry_interval_ms(
    started_at_unix_ms: Option<u64>,
    now_unix_ms: u64,
) -> u64 {
    let wait_age_ms = now_unix_ms.saturating_sub(started_at_unix_ms.unwrap_or(now_unix_ms));
    (wait_age_ms / 4).clamp(
        RECIPIENT_INVITE_JOIN_MIN_RETRY_ATTENTION_MS,
        RECIPIENT_INVITE_JOIN_MAX_RETRY_ATTENTION_MS,
    )
}

fn claimed_invite_summary_targets_current_device(
    summary: &facets_store::StoredClaimedInviteAuthoritySummary,
    account_id: &str,
    device_id: &str,
    device_binding_id: &str,
    now_unix_ms: u64,
) -> bool {
    summary.invite_state == InviteState::Claimed
        && summary.expires_at_unix_ms > now_unix_ms
        && summary
            .intended_recipient_binding
            .account_subject
            .as_deref()
            == Some(account_id)
        && summary.claimed_by_device_id.as_deref() == Some(device_id)
        && summary.claimed_by_device_binding_id.as_deref() == Some(device_binding_id)
}

fn claimed_processing_candidate_from_summary(
    summary: &facets_store::StoredClaimedInviteAuthoritySummary,
) -> ClaimedInviteProcessingCandidate {
    ClaimedInviteProcessingCandidate {
        invite_id: summary.invite_id.clone(),
        space_id: summary.space_id.clone(),
        invite_state: summary.invite_state,
        inviter_account_subject: summary.inviter_binding.account_subject.clone(),
        recipient_account_subject: summary.intended_recipient_binding.account_subject.clone(),
        claimed_by_participant_id: summary.claimed_by_participant_id.clone(),
        claimed_by_device_id: summary.claimed_by_device_id.clone(),
        claimed_by_device_binding_id: summary.claimed_by_device_binding_id.clone(),
        expected_joiner_bootstrap_control_event_id: summary
            .expected_joiner_bootstrap_control_event_id
            .clone(),
    }
}

fn joined_welcome_key_package_identity(
    invite: &facets_store::StoredInviteAuthorityRecord,
) -> Result<String, crate::RuntimeDiagnosticErrorClass> {
    if let Some(key_package_bytes) = invite.key_package_bytes.as_deref() {
        return facets_store::openmls_key_package_content_identity(key_package_bytes)
            .map_err(|_| crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID);
    }
    invite
        .pruned_key_package_bytes_sha256
        .clone()
        .ok_or(crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID)
}

fn recipient_invitee_join_state_reason(
    state: LocalRuntimeState,
) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
    match state {
        LocalRuntimeState::Locked => Err(crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED),
        LocalRuntimeState::Error => Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR),
        LocalRuntimeState::Paused | LocalRuntimeState::Offline => {
            Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY)
        }
        LocalRuntimeState::Unlocked
        | LocalRuntimeState::AccountBound
        | LocalRuntimeState::SpaceGranted
        | LocalRuntimeState::LocalStoreOpen
        | LocalRuntimeState::SyncEnrolled
        | LocalRuntimeState::RuntimeMaterialReady => Ok(()),
    }
}

pub(crate) fn recipient_invite_join_completion(
    store: &mut dyn crate::LocalRuntimeStore,
    vault_id: &str,
    issued_epoch: u64,
    invite: &ClaimedInviteProcessingCandidate,
) -> Result<RecipientInviteJoinCompletion, StoreError> {
    if !claimed_invite_authority_material_matches(store, invite)? {
        return Ok(RecipientInviteJoinCompletion::NotApplied);
    }

    let Some(recipient_account_subject) = invite.recipient_account_subject.as_deref() else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    let Some(participant_id) = invite.claimed_by_participant_id.as_deref() else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    let Some(device_id) = invite.claimed_by_device_id.as_deref() else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    let Some(member) =
        store.load_space_member_authority_record(&invite.space_id, participant_id)?
    else {
        return Ok(RecipientInviteJoinCompletion::NotApplied);
    };
    if member.membership_state == facets_store::SpaceMembershipState::Revoked {
        return Ok(RecipientInviteJoinCompletion::Complete);
    }
    let expected_epoch = member
        .granted_at_epoch
        .max(
            issued_epoch
                .checked_add(1)
                .ok_or(StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                })?,
        );

    for stream_id in [
        facets_store::space_operational_stream_id(&invite.space_id),
        facets_sync::files_tree_stream_id(&invite.space_id),
    ] {
        let Some(grant) = store.load_space_grant_record(
            vault_id,
            &facets_sync::ScopeId::for_space(&invite.space_id),
            &stream_id,
        )?
        else {
            return Ok(RecipientInviteJoinCompletion::MissingDerivedStreams);
        };
        if grant.space_id.as_deref() != Some(invite.space_id.as_str())
            || grant.account_subject != recipient_account_subject
            || grant.participant_id != participant_id
            || grant.local_device_id != device_id
            || grant.accepted_epoch < expected_epoch
            || grant.grant_epoch < expected_epoch
        {
            return Ok(RecipientInviteJoinCompletion::MissingDerivedStreams);
        }
        match grant.grant_state {
            SpaceGrantState::Active => {}
            SpaceGrantState::RemovalPending => {
                return Ok(RecipientInviteJoinCompletion::Complete);
            }
            SpaceGrantState::Paused
            | SpaceGrantState::Revoked
            | SpaceGrantState::Denied
            | SpaceGrantState::Unavailable => {
                return Ok(RecipientInviteJoinCompletion::MissingDerivedStreams);
            }
        }
    }

    let lifecycle_complete =
        store
            .list_membership_lifecycle_evidence()?
            .into_iter()
            .any(|evidence| {
                facets_runtime_foundation::membership_policy::MembershipLifecycle::recipient_lifecycle_is_terminal(
                    &evidence,
                    &invite.space_id,
                    Some(participant_id),
                    expected_epoch,
                )
            });
    if !lifecycle_complete {
        return Ok(RecipientInviteJoinCompletion::PendingBaselineInstallation);
    }

    Ok(RecipientInviteJoinCompletion::Complete)
}

fn invitee_join_mls_artifact_error_reason(
    error: crate::MlsArtifactReceiveError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        crate::MlsArtifactReceiveError::Store(
            crate::RuntimeStoreAccessError::Store(StoreError::StoreUnavailable { .. })
            | crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. },
        ) => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
        crate::MlsArtifactReceiveError::Relay { .. } => {
            crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE
        }
        crate::MlsArtifactReceiveError::RemovalCatchupPending
        | crate::MlsArtifactReceiveError::OwnStagedCommitSettling => {
            crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE
        }
        crate::MlsArtifactReceiveError::Store(_)
        | crate::MlsArtifactReceiveError::Decode(_)
        | crate::MlsArtifactReceiveError::Crypto(_)
        | crate::MlsArtifactReceiveError::ClosureGate(_) => {
            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID
        }
    }
}

fn invitee_join_keying_error_reason(error: StoreError) -> crate::RuntimeDiagnosticErrorClass {
    if let StoreError::SyncGateFailed { reason, .. } = error {
        crate::diagnostics::runtime_store_gate_diagnostic_class(reason)
    } else if matches!(error, StoreError::StoreUnavailable { .. }) {
        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
    } else {
        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID
    }
}

fn report_with_acknowledgement_failure(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    state: LocalRuntimeState,
    report: RuntimeCommandReport,
    acknowledged: Result<(), StoreError>,
) -> RuntimeCommandReport {
    if let Err(error) = &acknowledged {
        diagnostics.record_runtime_local_failure(
            "recipient-invite-join",
            crate::RuntimeDiagnosticStage::ENVELOPE_ACKNOWLEDGE,
            { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ENVELOPE_ACKNOWLEDGE, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) },
            false,
        );
    }
    match acknowledged {
        Err(error)
            if report.status
                == crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied =>
        {
            RuntimeCommandReport::unavailable(state, invitee_join_fresh_rejoin_error_reason(error))
        }
        _ => report,
    }
}

fn invitee_join_fresh_rejoin_error_reason(error: StoreError) -> crate::RuntimeDiagnosticErrorClass {
    if matches!(error, StoreError::StoreUnavailable { .. }) {
        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
    } else {
        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID
    }
}

fn invitee_join_stream_enrollment_error_reason(
    error: crate::RuntimeStoreAccessError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. }
        | crate::RuntimeStoreAccessError::Store(StoreError::StoreUnavailable { .. }) => {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        }
        crate::RuntimeStoreAccessError::SyncGateFailed {
            reason:
                crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired
                    | crate::SecurityFailureCode::ProviderUnavailable
                    | crate::SecurityFailureCode::AccountMismatch
                    | crate::SecurityFailureCode::StoreUnavailable,
                )
                | crate::SyncGateRefusal::RuntimeAccountBindingUnavailable,
            ..
        } => error.diagnostic_class(),
        crate::RuntimeStoreAccessError::SyncGateFailed { .. }
        | crate::RuntimeStoreAccessError::Store(_) => {
            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID
        }
    }
}
