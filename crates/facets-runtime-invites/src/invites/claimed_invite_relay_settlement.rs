use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig;
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::FrozenRelayHeads;

use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::InviteAdmissionRefusal;
use facets_runtime_foundation::cloud_session::transport::CloudSessionFencedSyncTransport;
use facets_store::{
    NewInviteAuthorityRecord, NewSpaceMembershipReconciliationJob,
    SpaceMembershipReconciliationOperation, SpaceMembershipState, StoredInviteAuthorityRecord,
    SyncOutboxStatus,
};
use facets_sync::positive_unix_time_ms;

fn relay_reports_roster_epoch_conflict(error: &facets_sync::RelayClientError) -> bool {
    matches!(
        error.public_parent(),
        facets_sync::RelayClientError::Relay { status: 409, error, .. }
            if error.code == facets_sync::RelayErrorCode::Conflict
    )
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn reserve_atomic_admission_epoch(
        &self,
        binding: &RuntimeAccountBinding,
        space_id: &facets_sync::SpaceId,
        base_epoch: u64,
        client_mutation_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, InviteAdmissionRefusal> {
        let target_epoch = base_epoch
            .checked_add(1)
            .ok_or(InviteAdmissionRefusal::NumericRange)?;
        if self.another_membership_change_holds_the_epoch(space_id, client_mutation_id)? {
            return Err(InviteAdmissionRefusal::AdmissionLeaseHeld);
        }
        #[cfg(any(test, feature = "test-support"))]
        if !matches!(
            self.invite_orchestration
                .test_roster_settlement()
                .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?,
            crate::TestClaimedInviteRosterSettlement::RequireConfiguredRelay
        ) {
            let document_stream_id = facets_sync::space_document_lane_stream_id(space_id);
            let frozen_heads = {
                let mut store = self.store.main_store_handle_lock().map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    InviteAdmissionRefusal::StoreUnavailable
                })?;
                [
                    facets_sync::SPACE_AUTHORITY_STREAM_ID,
                    document_stream_id.as_str(),
                ]
                .into_iter()
                .map(|stream_id| {
                    Ok::<_, InviteAdmissionRefusal>(facets_sync::ScopeFrozenRelayHead {
                        stream_id: stream_id.to_string(),
                        relay_sequence: self
                            .host
                            .frozen_head_lane_cursor(
                                store.as_mut(),
                                &facets_sync::ScopeId::for_space(space_id),
                                stream_id,
                            )
                            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?,
                    })
                })
                .collect::<Result<Vec<_>, _>>()?
            };
            self.invite_orchestration
                .record_admission_lease_grant(client_mutation_id, std::time::Instant::now());
            return Ok(facets_sync::ScopeEpochReservationResponse {
                granted: true,
                held_by_peer: false,
                cool_down_until_unix_ms: 0,
                frozen_heads,
                expires_at_unix_ms: positive_unix_time_ms()
                    .and_then(|now| now.checked_add(facets_sync::SCOPE_EPOCH_RESERVATION_TTL_MS))
                    .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?,
            });
        }
        let configured = self
            .configured_cloud_relay_config_for_invite_settlement(relay_base_url)
            .map_err(InviteAdmissionRefusal::from)?;
        let headers = configured
            .relay_config
            .control_plane_headers
            .as_ref()
            .ok_or(InviteAdmissionRefusal::AccountBindingRequired)?;
        if !control_plane_actor_matches_binding(&binding.account_id, headers) {
            return Err(InviteAdmissionRefusal::AccountBindingMismatch);
        }
        let request = facets_sync::ScopeEpochReservationRequest {
            scope_id: facets_sync::ScopeId::for_space(&(space_id).clone())
                .into_string()
                .into(),
            stream_ids: vec![
                facets_sync::SPACE_AUTHORITY_STREAM_ID.to_string(),
                facets_sync::space_document_lane_stream_id(space_id),
            ],
            client_mutation_id: client_mutation_id.to_string(),
            base_epoch,
            target_epoch,
        };
        let response = self
            .host
            .prepare_epoch_reservation(&configured.relay_config, space_id, request)
            .and_then(|relay| {
                self.host
                    .reserve_admission_epoch(CloudSessionFencedSyncTransport::new(
                        std::sync::Arc::clone(self.cloud_session_authority),
                        configured.cloud_session_fence,
                        relay,
                    ))
            });
        let received_at = std::time::Instant::now();
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::ADMISSION_EPOCH_RESERVE,
                    &error,
                );
                if relay_reports_roster_epoch_conflict(&error) {
                    self.host.request_claimed_invite_admission_catch_up(
                        space_id,
                        positive_unix_time_ms()
                            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?,
                    );
                    return Err(InviteAdmissionRefusal::AdmissionCatchUpPending);
                }
                return Err(self.claimed_invite_relay_refusal(space_id, &error));
            }
        };
        if !response.granted {
            return Err(if response.cool_down_until_unix_ms > 0 {
                InviteAdmissionRefusal::AdmissionLeaseCoolDown
            } else {
                InviteAdmissionRefusal::AdmissionLeaseHeld
            });
        }
        self.invite_orchestration
            .record_admission_lease_grant(client_mutation_id, received_at);
        let frozen_head_ahead = self
            .host
            .catch_up_through_blocking(
                &facets_sync::ScopeId::for_space(space_id),
                &FrozenRelayHeads {
                    heads: response.frozen_heads.clone(),
                },
            )
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?;
        if let Some(ahead) = frozen_head_ahead {
            self.diagnostics.record_runtime_operation_transition(
                crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                    relay_head_sequence: Some(ahead.relay_sequence),
                    accepted_cursor_sequence: Some(ahead.accepted_cursor_sequence),
                    detail: Some(ahead.lane.diagnostic_detail()),
                    ..crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                        "invite-membership-admission",
                        crate::RuntimeDiagnosticStage::ADMISSION_FROZEN_HEAD_AHEAD,
                        "catch-up-requested",
                        "sync-scope",
                    )
                },
            );
            self.host.request_claimed_invite_admission_catch_up(
                space_id,
                positive_unix_time_ms().ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?,
            );
            return Err(InviteAdmissionRefusal::AdmissionCatchUpPending);
        }
        Ok(response)
    }

    fn claimed_invite_relay_refusal(
        &self,
        space_id: &facets_sync::SpaceId,
        error: &facets_sync::RelayClientError,
    ) -> InviteAdmissionRefusal {
        if let (facets_sync::RelayFailureClass::Retryable(_), Some(now_unix_ms)) = (
            facets_sync::classify_relay_client_error(error),
            positive_unix_time_ms(),
        ) {
            self.host
                .request_claimed_invite_admission_catch_up(space_id, now_unix_ms);
        }
        relay_settlement_error_reason(error)
    }

    fn claimed_invite_store_refusal(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: impl Into<crate::RuntimeStoreAccessError>,
    ) -> InviteAdmissionRefusal {
        let error = error.into();
        self.diagnostics.record_runtime_local_failure(
            "invite-membership-admission",
            stage,
            {
                self.diagnostics
                    .record_store_access_error_causes(stage, &error);
                error.diagnostic_class()
            },
            error.diagnostic_retryable(),
        );
        InviteAdmissionRefusal::StoreUnavailable
    }

    fn relay_accepted_membership_job_refusal(
        &self,
        error: facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::MembershipReconciliationDrainError<facets_sync::RelayClientError>,
    ) -> InviteAdmissionRefusal {
        use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::MembershipReconciliationDrainError;
        let stage = crate::RuntimeDiagnosticStage::ADMISSION_STAGED_SETTLEMENT;
        let diagnostic = match error {
            MembershipReconciliationDrainError::MissingRelayConfig => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    stage,
                    crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING,
                    true,
                )
            }
            MembershipReconciliationDrainError::RelayConfig(error) => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                    "invite-membership-admission",
                    stage,
                    &error,
                )
            }
            MembershipReconciliationDrainError::Start(error) => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    stage,
                    error.diagnostic_class(),
                    false,
                )
            }
            MembershipReconciliationDrainError::Store(error) => {
                let error = crate::RuntimeStoreAccessError::Store(error);
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    stage,
                    { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ADMISSION_STAGED_SETTLEMENT, &error); error.diagnostic_class() },
                    error.diagnostic_retryable(),
                )
            }
            MembershipReconciliationDrainError::Invariant(_)
            | MembershipReconciliationDrainError::NumericRange => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    stage,
                    crate::RuntimeDiagnosticErrorClass::MEMBERSHIP_RECONCILIATION_FAILED_CLOSED,
                    false,
                )
            }
        };
        self.diagnostics.record_runtime_operation_error(diagnostic);
        InviteAdmissionRefusal::StoreUnavailable
    }

    fn another_membership_change_holds_the_epoch(
        &self,
        space_id: &facets_sync::SpaceId,
        client_mutation_id: &str,
    ) -> Result<bool, InviteAdmissionRefusal> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            InviteAdmissionRefusal::StoreUnavailable
        })?;
        let jobs = store
            .list_space_membership_reconciliation_jobs(space_id).map_err(|error| {self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_COMPETING_JOBS_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);InviteAdmissionRefusal::StoreUnavailable})?;
        for job in jobs {
            if job.client_mutation_id == client_mutation_id
                || !matches!(
                    job.status,
                    facets_store::SpaceMembershipReconciliationStatus::Pending
                        | facets_store::SpaceMembershipReconciliationStatus::Publishing
                        | facets_store::SpaceMembershipReconciliationStatus::FailedRetryable
                )
            {
                continue;
            }
            if job.operation == SpaceMembershipReconciliationOperation::CloseSpace
                || store
                    .load_space_membership_epoch_transition_candidate(&job.job_id).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).map_err(|error| {self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_COMPETING_CANDIDATE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);InviteAdmissionRefusal::StoreUnavailable})?
                    .is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn preflight_claimed_invite_relay_admission(
        &self,
        binding: &RuntimeAccountBinding,
        invite: &StoredInviteAuthorityRecord,
        relay_base_url: Option<&str>,
    ) -> Result<(), InviteAdmissionRefusal> {
        #[cfg(any(test, feature = "test-support"))]
        match self
            .invite_orchestration
            .test_roster_settlement()
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
        {
            crate::TestClaimedInviteRosterSettlement::Accept => return Ok(()),
            crate::TestClaimedInviteRosterSettlement::Reject(reason) => return Err(reason),
            crate::TestClaimedInviteRosterSettlement::PreflightAcceptReconcileReject(_) => {
                return Ok(())
            }
            crate::TestClaimedInviteRosterSettlement::RequireConfiguredRelay => {}
        }
        let relay_scope_bootstrap_pending = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?;
            let authority = store
                .load_space_authority_record(&invite.space_id)
                .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
                .ok_or(InviteAdmissionRefusal::SpaceAuthorityRequired)?;
            let outbox = store
                .load_sync_outbox_stream_state(&authority.sync_scope_id, &authority.sync_stream_id)
                .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?;
            outbox
                .first_control_status
                .is_some_and(|status| status != SyncOutboxStatus::Acknowledged)
        };
        if relay_scope_bootstrap_pending {
            return Err(InviteAdmissionRefusal::RelayScopeBootstrapPending);
        }
        let invite_label = self.open_invite_seat_label(&invite.invite_id)?;
        self.request_invite_seat(
            binding,
            &invite.space_id,
            facets_sync::SpaceAdmissionPreflightRequest {
                invite_label,
                hold_until_unix_ms: None,
                replaces_invite_label: None,
            },
            relay_base_url,
        )
    }

    pub(crate) fn hold_open_invite_seat(
        &self,
        binding: &RuntimeAccountBinding,
        record: &NewInviteAuthorityRecord,
    ) -> Result<(), InviteAdmissionRefusal> {
        let replaced_invite_id = match record.intended_recipient_binding.claim_handle.as_deref() {
            Some(claim_handle) => self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(|error| {
                    self.claimed_invite_store_refusal(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        error,
                    )
                })?
                .load_superseded_invite_id_last_sent_to_claim_handle(
                    &record.space_id,
                    &binding.account_id,
                    claim_handle,
                )
                .map_err(|error| {
                    self.claimed_invite_store_refusal(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        error,
                    )
                })?,
            None => None,
        };
        let replaces_invite_label = match replaced_invite_id {
            Some(invite_id) => self.open_invite_seat_label(&invite_id)?,
            None => None,
        };
        self.request_invite_seat(
            binding,
            &record.space_id,
            facets_sync::SpaceAdmissionPreflightRequest {
                invite_label: self.open_invite_seat_label(&record.invite_id)?,
                hold_until_unix_ms: Some(record.expires_at_unix_ms),
                replaces_invite_label,
            },
            None,
        )
    }

    pub(crate) fn open_invite_seat_label(
        &self,
        invite_id: &str,
    ) -> Result<Option<String>, InviteAdmissionRefusal> {
        self.host
            .issued_invite_open_seat_label(invite_id)
            .map(Some)
            .map_err(InviteAdmissionRefusal::from)
    }

    fn request_invite_seat(
        &self,
        binding: &RuntimeAccountBinding,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionPreflightRequest,
        relay_base_url: Option<&str>,
    ) -> Result<(), InviteAdmissionRefusal> {
        let configured = self
            .configured_cloud_relay_config_for_invite_settlement(relay_base_url)
            .map_err(InviteAdmissionRefusal::from)?;
        let headers = configured
            .relay_config
            .control_plane_headers
            .as_ref()
            .ok_or(InviteAdmissionRefusal::AccountBindingRequired)?;
        if !control_plane_actor_matches_binding(&binding.account_id, headers) {
            return Err(InviteAdmissionRefusal::AccountBindingMismatch);
        }
        let response = self
            .host
            .prepare_membership_preflight(&configured.relay_config, space_id, request)
            .and_then(|relay| {
                self.host
                    .preflight_admission(CloudSessionFencedSyncTransport::new(
                        std::sync::Arc::clone(self.cloud_session_authority),
                        configured.cloud_session_fence,
                        relay,
                    ))
            })
            .map_err(|error| {
                self.host.record_runtime_relay_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::RELAY_PREFLIGHT,
                    &error,
                );
                self.claimed_invite_relay_refusal(space_id, &error)
            })?;
        match response.rejection {
            Some(rejection) => {
                Err(facets_sync::relay_limit_rejection_error_class(&rejection).into())
            }
            None if response.available => Ok(()),
            None => Err(InviteAdmissionRefusal::RelaySettlementDenied),
        }
    }

    pub fn settle_staged_atomic_admission(
        &self,
        binding: &RuntimeAccountBinding,
        job: &NewSpaceMembershipReconciliationJob,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, InviteAdmissionRefusal> {
        let stored_job = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?
            .list_space_membership_reconciliation_jobs(&job.space_id)
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
            .into_iter()
            .find(|candidate| candidate.job_id == job.job_id)
            .ok_or(InviteAdmissionRefusal::MembershipProofUnavailable)?;
        let proof = self
            .host
            .membership_reconciliation_proof_from_store(&stored_job)
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
            .ok_or(InviteAdmissionRefusal::MembershipProofUnavailable)?;
        if proof.reserved_at_relay_sequence.is_some()
            && self
                .host
                .admission_lease_send_check(&stored_job.client_mutation_id)
                == facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionLeaseSendCheck::MarginSpent
        {
            return Err(InviteAdmissionRefusal::AdmissionLeaseDeadline);
        }

        #[cfg(any(test, feature = "test-support"))]
        match self
            .invite_orchestration
            .test_roster_settlement()
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
        {
            crate::TestClaimedInviteRosterSettlement::Accept => {
                let candidate = self
                    .store
                    .main_store_handle_lock()
                    .map_err(|error| {
                        self.diagnostics
                            .record_runtime_operation_error(error.diagnostic());
                        InviteAdmissionRefusal::StoreUnavailable
                    })?
                    .load_space_membership_epoch_transition_candidate(&stored_job.job_id)
                    .inspect_err(|error| {
                        self.diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                    })
                    .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
                    .ok_or(InviteAdmissionRefusal::MembershipProofUnavailable)?;
                let roster = synthetic_atomic_admission_roster_response(
                    job,
                    &candidate.sync_transition.authority,
                )?;
                let admission = candidate
                    .admission_candidate
                    .ok_or(InviteAdmissionRefusal::MembershipProofUnavailable)?;
                let mut relay_heads = admission
                    .frozen_heads
                    .into_iter()
                    .map(|head| (head.stream_id, head.relay_sequence))
                    .collect::<std::collections::BTreeMap<_, _>>();
                let control_relay_sequence = relay_heads
                    .get_mut(&proof.control_envelope.stream_id)
                    .ok_or(InviteAdmissionRefusal::MembershipProofUnavailable)?;
                *control_relay_sequence = control_relay_sequence
                    .checked_add(1)
                    .ok_or(InviteAdmissionRefusal::NumericRange)?;
                let control_relay_sequence = *control_relay_sequence;
                self.invite_orchestration
                    .record_test_accepted_admission_replay(
                        vec![(proof.control_envelope.clone(), control_relay_sequence)],
                        proof.mls_artifacts.artifacts.clone(),
                    )
                    .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?;
                if self
                    .host
                    .complete_relay_accepted_membership_job(
                        &stored_job,
                        Some(control_relay_sequence),
                    )
                    .is_err()
                {
                    return Err(InviteAdmissionRefusal::StoreUnavailable);
                }
                return Ok(roster);
            }
            crate::TestClaimedInviteRosterSettlement::Reject(reason) => return Err(reason),
            crate::TestClaimedInviteRosterSettlement::PreflightAcceptReconcileReject(reason) => {
                return Err(reason)
            }
            crate::TestClaimedInviteRosterSettlement::RequireConfiguredRelay => {}
        }

        let configured = self
            .configured_cloud_relay_config_for_invite_settlement(relay_base_url)
            .map_err(InviteAdmissionRefusal::from)?;
        let headers = configured
            .relay_config
            .control_plane_headers
            .clone()
            .ok_or(InviteAdmissionRefusal::AccountBindingRequired)?;
        if !control_plane_actor_matches_binding(&binding.account_id, &headers) {
            return Err(InviteAdmissionRefusal::AccountBindingMismatch);
        }
        let mut request = self
            .host
            .reconciliation_request_from_job(job, Some(proof))
            .map_err(|_| InviteAdmissionRefusal::RelaySettlementInvalid)?;
        let admitted_invite_id = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?
            .load_invite_id_claimed_by_participant(&job.space_id, &job.target_member_id)
            .map_err(|error| {
                self.claimed_invite_store_refusal(
                    crate::RuntimeDiagnosticStage::ADMISSION_STAGED_SETTLEMENT,
                    error,
                )
            })?;
        request.invite_label = match admitted_invite_id {
            Some(invite_id) => self.open_invite_seat_label(&invite_id)?,
            None => None,
        };
        let now_unix_ms =
            positive_unix_time_ms().ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        if self
            .host
            .start_admission_send(&stored_job.job_id, now_unix_ms)
            .map_err(|error| {
                self.claimed_invite_store_refusal(
                    crate::RuntimeDiagnosticStage::ADMISSION_STAGED_SETTLEMENT,
                    error,
                )
            })?
            == facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionSendStart::CancelledForRemovedDevice
        {
            return Err(InviteAdmissionRefusal::DeviceAdmissionDenied);
        }
        let response = match self
            .host
            .prepare_membership_reconciliation(&configured.relay_config, &job.space_id, request)
            .and_then(|relay| {
                self.host
                    .submit_admission_reconciliation(CloudSessionFencedSyncTransport::new(
                        std::sync::Arc::clone(self.cloud_session_authority),
                        configured.cloud_session_fence.clone(),
                        relay,
                    ))
            }) {
            Ok(response) => response,
            Err(error)
                if matches!(
                    error.public_parent(),
                    facets_sync::RelayClientError::RequestInvalidated
                ) =>
            {
                return Err(InviteAdmissionRefusal::CloudSessionUnavailable)
            }
            Err(error) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::RuntimeOperationErrorDiagnostic::from_relay_failure(
                        crate::RuntimeDiagnosticStage::MEMBERSHIP_ROSTER_SETTLEMENT,
                        &error,
                    ),
                );
                let reason = self.claimed_invite_relay_refusal(&job.space_id, &error);
                return Err(reason);
            }
        };
        self.host
            .validate_membership_reconciliation_acceptance(job, &response)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_ACCEPTANCE_VALIDATE,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
                InviteAdmissionRefusal::RelaySettlementDenied
            })?;
        self.host
            .complete_relay_accepted_membership_job(&stored_job, response.control_relay_sequence)
            .map_err(|error| self.relay_accepted_membership_job_refusal(error))?;
        Ok(response.roster)
    }

    pub(crate) fn consume_claimant_sibling_key_packages<T>(
        &self,
        relay: &mut T,
        headers: &facets_sync::RelayControlPlaneHeaders,
        owner: &crate::InviteEnvelopeOwnerSecret,
        claimant_account_id: &str,
        invite_id: &str,
        claimant_device_id: &str,
    ) -> Result<Vec<crate::RuntimeConsumedRecipientKeyPackage>, InviteAdmissionRefusal>
    where
        T: crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        relay
            .consume_key_packages(
                headers,
                owner,
                claimant_account_id,
                invite_id,
                Some(claimant_device_id),
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_operation_error(
                    crate::RuntimeOperationErrorDiagnostic::from_relay_failure(
                        crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_FETCH,
                        &error,
                    ),
                );
                InviteAdmissionRefusal::RelayUnavailable
            })
    }

    fn configured_cloud_relay_config_for_invite_settlement(
        &self,
        relay_base_url: Option<&str>,
    ) -> Result<RuntimeCloudRelayConfig, crate::RuntimeCloudRelayConfigError> {
        match relay_base_url {
            Some(base_url) => self.host.configured_cloud_relay_config_from_base_url_at(
                base_url.to_string(),
                positive_unix_time_ms().ok_or(
                    crate::RuntimeCloudRelayConfigError::CloudSession(
                        crate::RuntimeCloudSessionError::RefreshUnavailable,
                    ),
                )?,
            ),
            None => self.host.configured_cloud_relay_config_for_sync_context(),
        }
    }
}

pub fn delivered_invite_material_error_class(
    error: facets_crypto::DeliveredInviteMaterialError,
) -> crate::RuntimeDiagnosticErrorClass {
    crate::diagnostics::runtime_delivered_invite_material_error_class(&error)
}

fn relay_settlement_error_reason(error: &facets_sync::RelayClientError) -> InviteAdmissionRefusal {
    match (
        error.public_parent(),
        facets_sync::classify_relay_client_error(error),
    ) {
        (facets_sync::RelayClientError::RequestInvalidated, _) => {
            InviteAdmissionRefusal::CloudSessionUnavailable
        }
        (facets_sync::RelayClientError::Relay { error, .. }, _) => {
            facets_sync::relay_error_response_error_class(error).into()
        }
        (_, facets_sync::RelayFailureClass::Retryable(_)) => {
            InviteAdmissionRefusal::RelayUnavailable
        }
        (
            _,
            facets_sync::RelayFailureClass::Refused(_)
            | facets_sync::RelayFailureClass::RequestInvalid(_),
        ) => InviteAdmissionRefusal::RelaySettlementDenied,
    }
}

fn control_plane_actor_matches_binding(
    binding_account_id: &str,
    headers: &facets_sync::RelayControlPlaneHeaders,
) -> bool {
    headers.facets_account_id == binding_account_id
}

#[cfg(any(test, feature = "test-support"))]
impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn test_fixture_reject_claimed_invite_roster_settlement(
        &self,
        reason: InviteAdmissionRefusal,
    ) {
        self.invite_orchestration
            .set_test_roster_settlement(crate::TestClaimedInviteRosterSettlement::Reject(reason));
    }

    pub fn test_fixture_require_configured_relay_claimed_invite_roster_settlement(&self) {
        self.invite_orchestration.set_test_roster_settlement(
            crate::TestClaimedInviteRosterSettlement::RequireConfiguredRelay,
        );
    }

    pub fn test_fixture_accept_claimed_invite_roster_settlement(&self) {
        self.invite_orchestration
            .set_test_roster_settlement(crate::TestClaimedInviteRosterSettlement::Accept);
    }

    pub fn test_fixture_accept_preflight_reject_claimed_invite_reconcile(
        &self,
        reason: InviteAdmissionRefusal,
    ) {
        self.invite_orchestration.set_test_roster_settlement(
            crate::TestClaimedInviteRosterSettlement::PreflightAcceptReconcileReject(reason),
        );
    }
}

pub(crate) fn claimed_invite_reconciliation_job(
    binding: &RuntimeAccountBinding,
    author: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    result: &facets_store::InviteClaimResult,
    next_authority: &facets_store::NewSyncAuthorityState,
    target_member_registration_commitment: facets_sync::SpaceMemberRegistrationCommitment,
    invite_admission_delivery: Option<facets_store::SpaceMembershipInviteAdmissionDelivery>,
    client_mutation_id: String,
    now_unix_ms: u64,
) -> Result<NewSpaceMembershipReconciliationJob, InviteAdmissionRefusal> {
    let invite = &result.invite;
    let target_account_subject = invite
        .intended_recipient_binding
        .account_subject
        .clone()
        .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
    let target_member_id = invite
        .claimed_by_participant_id
        .clone()
        .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
    let target_participant = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == target_member_id)
        .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
    let frontier = &next_authority.authority.authority_frontier_id;
    let base_epoch = next_authority
        .authority
        .accepted_epoch
        .checked_sub(1)
        .ok_or(InviteAdmissionRefusal::NumericRange)?;
    Ok(NewSpaceMembershipReconciliationJob {
        job_id: format!("claimed-invite-seat-settlement:{frontier}"),
        space_id: invite.space_id.clone(),
        authority_event_id: frontier.clone(),
        client_mutation_id,
        operation: SpaceMembershipReconciliationOperation::UpdateMemberRole,
        actor_account_id: binding.account_id.clone(),
        actor_device_id: author.device_id.clone(),
        actor_member_id: author.participant_id.clone(),
        target_member_id,
        target_account_id: target_account_subject.clone(),
        target_account_subject,
        target_member_registration_commitment: Some(target_member_registration_commitment),
        invite_envelope_id: Some(invite.invite_id.clone()),
        invite_admission_delivery,
        retired_device_label: None,
        from_role: invite.role,
        to_role: invite.role,
        target_state: SpaceMembershipState::Active,
        granted_at_epoch: target_participant.granted_at_epoch,
        publish_denied_at_epoch: target_participant.publish_denied_at_epoch,
        revoked_at_epoch: None,
        base_epoch,
        resulting_epoch: next_authority.authority.accepted_epoch,
        created_at_unix_ms: now_unix_ms,
    })
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn synthetic_atomic_admission_roster_response(
    job: &NewSpaceMembershipReconciliationJob,
    next_authority: &facets_store::NewSyncAuthorityState,
) -> Result<facets_sync::SpaceMembershipRosterResponse, InviteAdmissionRefusal> {
    let accepted_epoch = next_authority.authority.accepted_epoch;
    let mut member_ids = vec![&job.actor_member_id, &job.target_member_id];
    member_ids.dedup();
    let members = member_ids
        .into_iter()
        .map(|member_id| {
            let participant = next_authority
                .authority
                .participants
                .iter()
                .find(|participant| &participant.participant_id == member_id)
                .ok_or(InviteAdmissionRefusal::InvalidSpaceMembershipState)?;
            Ok(facets_sync::SpaceMemberRosterEntry {
                member_id: member_id.clone(),
                member_key_id: None,
                role: participant.role,
                state: facets_sync::SpaceMembershipRosterState::Active,
                granted_at_epoch: participant.granted_at_epoch,
                publish_denied_at_epoch: participant.publish_denied_at_epoch,
                revoked_at_epoch: None,
            })
        })
        .collect::<Result<Vec<_>, InviteAdmissionRefusal>>()?;
    Ok(facets_sync::SpaceMembershipRosterResponse {
        space_id: job.space_id.clone(),
        accepted_epoch,
        current_epoch: accepted_epoch,
        last_authority_event_id: None,
        members,
    })
}
