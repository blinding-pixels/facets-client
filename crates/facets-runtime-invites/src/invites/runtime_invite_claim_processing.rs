use super::InviteAdmissionRefusal;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::runtime_foundation::command_status::RuntimeInviteProcessingReport;
use crate::{
    InvitePackageRelayFailure, InvitePackageRelayTransport, ProcessDeliveredClaimPackageReport,
    ProcessDeliveredClaimPackageRequest, RuntimeCloudRelayConfigError,
};
use facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::ClaimedInviteGrantEvidence;
use facets_store::{
    AuthorityGrantSourceKind, InviteClaimResult, InviteRelayPackageUploadKind, InviteState,
    NewAuthorityGrantProvenanceRecord, NewSyncAuthorityState, StoreError,
};

fn record_admission_compensation_outcome(
    runtime: &RuntimeInviteOrchestration<'_, impl InviteOrchestrationRuntimeHost + ?Sized>,
    outcome: Result<
        facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RejectedAdmissionCompensation,
        crate::RuntimeStoreAccessError,
    >,
) -> Result<(), InviteAdmissionRefusal> {
    use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RejectedAdmissionCompensation;
    match outcome {
        Ok(RejectedAdmissionCompensation::Superseded) => {
            runtime.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::ADMISSION_COMPENSATION,
                    crate::RuntimeDiagnosticErrorClass::ADMISSION_COMPENSATION_SUPERSEDED,
                ),
            );
            Ok(())
        }
        Ok(RejectedAdmissionCompensation::Removal(
            crate::SpaceMembershipMutationOutcome::Applied,
        ))
        | Ok(RejectedAdmissionCompensation::Removal(
            crate::SpaceMembershipMutationOutcome::Replayed,
        )) => Ok(()),
        Ok(RejectedAdmissionCompensation::Removal(
            crate::SpaceMembershipMutationOutcome::Pending,
        )) => {
            runtime.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::ADMISSION_COMPENSATION,
                    crate::RuntimeDiagnosticErrorClass::ADMISSION_COMPENSATION_PENDING,
                ),
            );
            Ok(())
        }
        Err(error) => {
            runtime.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::ADMISSION_COMPENSATION,
                    crate::RuntimeDiagnosticErrorClass::ADMISSION_COMPENSATION_FAILED,
                ),
            );
            Err(error.into())
        }
    }
}

fn claimed_invite_grant_provenance(
    result: &InviteClaimResult,
    next_authority: &NewSyncAuthorityState,
    evidence: &ClaimedInviteGrantEvidence,
    authority_event_id: &str,
) -> Result<NewAuthorityGrantProvenanceRecord, crate::SecurityFailure> {
    let minted_account_subject = result
        .invite
        .intended_recipient_binding
        .account_subject
        .clone()
        .ok_or_else(|| crate::SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    Ok(NewAuthorityGrantProvenanceRecord {
        source_kind: AuthorityGrantSourceKind::InviteClaim,
        source_record_id: result.invite.invite_id.clone(),
        source_authority_event_id: authority_event_id.to_string(),
        claim_authority_event_id: Some(result.invite.authority_event_id.clone()),
        space_id: result.invite.space_id.clone(),
        minted_account_subject,
        minted_participant_id: result.invite.claimed_by_participant_id.clone(),
        minted_device_id: result.invite.claimed_by_device_id.clone(),
        authorized_by_participant_id: result.invite.inviter_binding.participant_id.clone(),
        authorized_by_device_id: result.invite.inviter_binding.device_id.clone(),
        accepted_epoch: next_authority.authority.accepted_epoch,
        trust_pin_entry_id: Some(evidence.trust_pin_entry_id().to_string()),
        trust_grade_at_approval: Some(evidence.trust_grade_at_approval().to_string()),
        authority_generation_at_approval: Some(evidence.authority_generation_at_approval()),
        authority_frontier_id: Some(next_authority.authority.authority_frontier_id.clone()),
        device_sequence_frontier: None,
    })
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn persist_invite_withdrawal(
        &self,
        binding: &RuntimeAccountBinding,
        invite_id: &str,
    ) -> Result<(), InviteAdmissionRefusal> {
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let context = self.host.current_context()?;
        let device_id = self
            .host
            .current_local_device_id_for_state(&binding.account_id, self.authority.state())?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::from(error);
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "invite-claim-processing",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                                &error,
                            );
                            crate::runtime_sync_access_error_class(&error)
                        },
                        error.diagnostic_retryable(),
                    ),
                );
                InviteAdmissionRefusal::StoreUnavailable
            })?;
        let invite = store
            .load_invite_authority_record(invite_id)
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_store_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })?
            .ok_or(InviteAdmissionRefusal::InviteRequired)?;
        if invite.inviter_binding.account_subject != binding.account_id {
            return Err(InviteAdmissionRefusal::OwnerAuthorityRequired);
        }
        let material = store
            .list_invite_relay_package_uploads_for_invite(invite_id)
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_store_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })?
            .into_iter()
            .find(|upload| upload.package_kind == InviteRelayPackageUploadKind::Envelope)
            .ok_or(InviteAdmissionRefusal::InviteRequired)?;
        let package =
            facets_crypto::parse_delivered_invite_envelope_package(&material.package_bytes)
                .map_err(|error| {
                    self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                    super::claimed_invite_relay_settlement::delivered_invite_material_error_class(
                        error,
                    ),
                    false,
                ),
            );
                    InviteAdmissionRefusal::InviteInvalid
                })?;
        let certificate = store
            .load_local_device_identity_certificate_record(
                &binding.account_id,
                &device_id,
                &context.device_binding_id,
            )
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_store_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })?
            .ok_or(InviteAdmissionRefusal::DeviceAuthorityRequired)?;
        let signer = facets_crypto::openmls_device_signing_key_pair_from_bytes(
            certificate.device_identity_private_key,
            certificate.device_identity_public_key,
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_DEVICE,
                    envelope_crypto_error_diagnostic_class(&error),
                    false,
                ),
            );
            InviteAdmissionRefusal::DeviceAuthorityRequired
        })?;
        let rejection = match store
            .load_invite_admission_rejection(invite_id)
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_store_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })? {
            Some(rejection) => rejection,
            None => facets_crypto::issue_signed_invite_withdrawal(
                &signer,
                &certificate.device_identity_certificate_bytes,
                &package.signed_invite_envelope_bytes,
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "invite-claim-processing",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_SIGN,
                        signed_invite_envelope_error_diagnostic_class(error),
                        false,
                    ),
                );
                InviteAdmissionRefusal::InviteInvalid
            })?,
        };
        store
            .record_invite_withdrawal(
                &binding.account_id,
                invite_id,
                &package.signed_invite_envelope_bytes,
                &rejection,
                Some(facets_store::NewInviteRelayPackageUpload {
                    upload_id: format!("invite-withdrawal:{invite_id}"),
                    package_kind: InviteRelayPackageUploadKind::AdmissionRejection,
                    invite_id: invite_id.to_string(),
                    recipient_claim_handle: invite.intended_recipient_binding.claim_handle,
                    inviter_display_name: None,
                    package_bytes: rejection.clone(),
                }),
                now_unix_ms,
            )
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })?;
        Ok(())
    }

    pub(super) fn record_invite_rejection_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::InviteAdmissionRejectionError,
    ) -> crate::SecurityFailureCode {
        match error {
            facets_store::InviteAdmissionRejectionError::SignedEnvelopeUnverified(error)
            | facets_store::InviteAdmissionRejectionError::RejectionSignatureUnverified(error) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        operation,
                        stage,
                        crate::diagnostics::runtime_signed_invite_envelope_error_class(error),
                        false,
                    ),
                );
                crate::SecurityFailureCode::InviteInvalid
            }
            facets_store::InviteAdmissionRejectionError::Store(error) => {
                self.record_invite_rejection_store_failure(operation, stage, error)
            }
            facets_store::InviteAdmissionRejectionError::Invalid(cause) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        operation,
                        stage,
                        crate::diagnostics::runtime_invite_rejection_diagnostic_class(*cause),
                        false,
                    ),
                );
                crate::SecurityFailureCode::InviteInvalid
            }
        }
    }

    pub(super) fn record_invite_rejection_store_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &StoreError,
    ) -> crate::SecurityFailureCode {
        let unavailable = matches!(
            error,
            StoreError::StoreUnavailable { .. }
                | StoreError::Sqlite(..)
                | StoreError::Validation(_)
                | StoreError::Serialization(_)
                | StoreError::Filesystem { .. }
                | StoreError::TimeFormat
                | StoreError::InvariantViolation(_)
        );
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                operation,
                stage,
                {
                    self.diagnostics.record_store_error_causes(stage, error);
                    crate::runtime_sync_store_error_class(error)
                },
                unavailable,
            ),
        );
        if unavailable {
            crate::SecurityFailureCode::StoreUnavailable
        } else {
            crate::SecurityFailureCode::InviteInvalid
        }
    }

    fn compensate_rejected_invite_admission(
        &self,
        invite: &facets_store::StoredInviteAuthorityRecord,
    ) -> Result<(), InviteAdmissionRefusal> {
        let member_id = invite
            .claimed_by_participant_id
            .as_deref()
            .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
        let admitted_member = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(|error| {
                    InviteAdmissionRefusal::from(crate::RuntimeStoreAccessError::from(error))
                })?;
            store.load_space_member_authority_record(&invite.space_id, member_id)
        };
        let admitted_at_epoch = admitted_member
            .map_err(|error| {
                InviteAdmissionRefusal::from(self.record_invite_rejection_store_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                ))
            })?
            .map(|member| member.granted_at_epoch);
        let compensation = match admitted_at_epoch {
            Some(admitted_at_epoch) => self.host.compensate_invite_admission_through_spaces(
                &invite.space_id,
                &invite.inviter_binding.participant_id,
                member_id,
                &invite.authority_event_id,
                admitted_at_epoch,
            ),
            None => Err(crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceMemberNotFound,
            }),
        };
        record_admission_compensation_outcome(self, compensation)
    }

    pub(crate) fn process_relay_claim_packages_for_current_authority(
        &self,
    ) -> RuntimeInviteProcessingReport {
        if let Err(error) = self.host.ensure_local_store_open() {
            return RuntimeInviteProcessingReport::unavailable(
                self.authority.state(),
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        &error,
                    );
                    error.diagnostic_class()
                },
                0,
            );
        }
        let state = self.authority.state();
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return RuntimeInviteProcessingReport::unavailable(
                    state,
                    error.diagnostic_class(),
                    0,
                );
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return RuntimeInviteProcessingReport::unavailable(state, error.diagnostic_class(), 0);
        }
        if let Err(error) = self.host.current_context() {
            return RuntimeInviteProcessingReport::unavailable(
                state,
                error.security_failure_diagnostic_class(),
                0,
            );
        }
        if let Err(error) = facets_clock_entropy::positive_unix_time_ms()
            .map_or(Ok(()), |now_unix_ms| {
                self.adopt_held_claim_route_invites(now_unix_ms)
            })
        {
            return RuntimeInviteProcessingReport::unavailable(state, error.diagnostic_class(), 0);
        }
        let awaiting_claim = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return RuntimeInviteProcessingReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        0,
                    );
                }
            };
            match store.load_invite_authority_records_awaiting_claim_for_inviter_account(
                &binding.account_id,
            ) {
                Ok(invites) => invites,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_CLAIM_AWAITING_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return RuntimeInviteProcessingReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        0,
                    );
                }
            }
        };
        let pre_admitted = match self
            .unaccepted_pre_admitted_invites(None)
            .map_err(|error| error.diagnostic_class())
        {
            Ok(invites) => invites,
            Err(reason) => return RuntimeInviteProcessingReport::unavailable(state, reason, 0),
        };
        if awaiting_claim.is_empty()
            && pre_admitted.iter().all(|invite| {
                invite.entry.state == facets_runtime_foundation::AccountInviteState::Ended
            })
        {
            return RuntimeInviteProcessingReport::applied(state, 0);
        }
        let mut relay = match self.claim_mailbox_relay() {
            Ok(relay) => relay,
            Err(reason) => return RuntimeInviteProcessingReport::unavailable(state, reason, 0),
        };
        let mut durable_transition_count = 0usize;
        const MAX_RELAY_CLAIM_PACKAGES_PER_TICK: usize = 4;
        let claims = awaiting_claim
            .iter()
            .filter(|invite| invite.intended_recipient_binding.claim_handle.is_some())
            .map(|invite| (invite.invite_id.as_str(), None))
            .chain(
                pre_admitted
                    .iter()
                    .filter(|invite| {
                        invite.entry.state != facets_runtime_foundation::AccountInviteState::Ended
                    })
                    .map(|invite| (invite.entry.invite_id.as_str(), Some(&invite.entry))),
            );
        for (invite_id, pre_admitted_entry) in claims {
            if durable_transition_count >= MAX_RELAY_CLAIM_PACKAGES_PER_TICK {
                break;
            }
            let processed = match pre_admitted_entry {
                Some(entry) => self.read_pre_admitted_acceptance_with(&mut relay, entry),
                None => {
                    let process_authority_event_id =
                        match self.host.invite_processing_authority_event_id(invite_id) {
                            Ok(authority_event_id) => authority_event_id,
                            Err(error) => {
                                let error =
                                    error.record_deferred_diagnostic(Some(self.diagnostics));
                                self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                                crate::RuntimeDiagnosticErrorClass::INVITES_CLAIM_PROCESS_EVENT_ID,
                                error.security_failure_diagnostic_class(),
                                false,
                            );
                                return RuntimeInviteProcessingReport::unavailable(
                                    state,
                                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                    durable_transition_count,
                                );
                            }
                        };
                    self.process_next_claim_package_from_relay(
                        &mut relay,
                        invite_id,
                        &facets_crypto::generate_prefixed_id("invite-claim"),
                        &process_authority_event_id,
                    )
                }
            };
            match processed.command.status {
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied => {
                    durable_transition_count = durable_transition_count.saturating_add(1);
                    if pre_admitted_entry.is_some() {
                        self.host
                            .background_enqueue_invite_processed_notification(invite_id);
                    }
                }
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable
                    if relay_claim_package_failure_is_invite_local(
                        processed
                            .command
                            .reason
                            .map(crate::RuntimeDiagnosticErrorClass::as_str),
                    ) => {}
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable => {
                    return RuntimeInviteProcessingReport {
                        command: processed.command,
                        durable_transition_count,
                    };
                }
            }
        }
        RuntimeInviteProcessingReport::applied(state, durable_transition_count)
    }

    fn claim_mailbox_relay(
        &self,
    ) -> Result<
        crate::CloudSessionFencedSyncTransport<H::PreAdmissionTransport>,
        crate::RuntimeDiagnosticErrorClass,
    > {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| {
                invite_relay_reason_from_cloud_config_error(error).diagnostic_class()
            })?;
        self.host
            .prepare_pre_admission_transport(configured)
            .map_err(|reason| reason.diagnostic_class())
    }

    pub(crate) fn read_pre_admitted_acceptance(
        &self,
        entry: &facets_runtime_foundation::AccountInviteEntry,
    ) -> ProcessDeliveredClaimPackageReport {
        match self.claim_mailbox_relay() {
            Ok(mut relay) => self.read_pre_admitted_acceptance_with(&mut relay, entry),
            Err(reason) => ProcessDeliveredClaimPackageReport::unavailable(
                self.authority.state(),
                reason,
                Vec::new(),
            ),
        }
    }

    fn read_pre_admitted_acceptance_with<T>(
        &self,
        relay: &mut T,
        entry: &facets_runtime_foundation::AccountInviteEntry,
    ) -> ProcessDeliveredClaimPackageReport
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError>
            + crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        let state = self.authority.state();
        let Ok(envelope) = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &entry.envelope_base64,
        ) else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_INVALID,
                Vec::new(),
            );
        };
        let process_authority_event_id = match self
            .host
            .invite_processing_authority_event_id(&entry.invite_id)
        {
            Ok(authority_event_id) => authority_event_id,
            Err(error) => {
                let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    error.security_failure_diagnostic_class(),
                    Vec::new(),
                );
            }
        };
        self.process_claim_mailbox(
            relay,
            &entry.invite_id,
            envelope,
            false,
            &facets_crypto::generate_prefixed_id("invite-claim"),
            &process_authority_event_id,
        )
    }

    pub fn admit_claimed_space_invites_for_sync_progress(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> facets_runtime_foundation::SpaceSyncStep {
        let report =
            self.process_claimed_space_invites_for_current_authority(space_id, now_unix_ms);
        if report.command.status
            == crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable
        {
            if !expected_claimed_invite_processing_unavailable(report.command.reason) {
                super::account_invite_obligations::record_unexpected_invite_processing_unavailable(
                    self,
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_ADMISSION,
                    report.command.reason,
                );
            }
            return facets_runtime_foundation::SpaceSyncStep::Waiting(
                claimed_invite_processing_wake(report.command.reason),
            );
        }
        if report.durable_transition_count == 0 {
            return facets_runtime_foundation::SpaceSyncStep::Settled;
        }
        facets_runtime_foundation::SpaceSyncStep::Progressed { follow_up: true }
    }

    pub(crate) fn process_claimed_space_invites_for_current_authority(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> RuntimeInviteProcessingReport {
        if let Err(error) = self.host.ensure_local_store_open() {
            return RuntimeInviteProcessingReport::unavailable(
                self.authority.state(),
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        &error,
                    );
                    error.diagnostic_class()
                },
                0,
            );
        }
        let state = self.authority.state();
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return RuntimeInviteProcessingReport::unavailable(
                    state,
                    error.diagnostic_class(),
                    0,
                );
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return RuntimeInviteProcessingReport::unavailable(state, error.diagnostic_class(), 0);
        }
        if let Err(error) = self.host.current_context() {
            return RuntimeInviteProcessingReport::unavailable(
                state,
                error.security_failure_diagnostic_class(),
                0,
            );
        }
        if self.host.sync_egress_stopped() {
            return RuntimeInviteProcessingReport::unavailable(
                state,
                crate::SyncGateRefusal::SyncServiceUnavailable.diagnostic_class(),
                0,
            );
        }
        let mut processed = 0;
        let (invite_ids, due) =
            match self.claimed_invite_processing_candidates(space_id, &binding, state, now_unix_ms)
            {
                Ok(candidates) => candidates,
                Err(report) => {
                    return RuntimeInviteProcessingReport {
                        command: report,
                        durable_transition_count: processed,
                    };
                }
            };
        self.settle_admissions_without_candidate(&due, &invite_ids, now_unix_ms);
        let mut first_unavailable = None;
        const MAX_CLAIMED_INVITES_PER_TICK: usize = 4;
        for invite_id in invite_ids.into_iter().take(MAX_CLAIMED_INVITES_PER_TICK) {
            let report = match self.host.invite_processing_authority_event_id(&invite_id) {
                Ok(authority_event_id) => {
                    self.process_claimed_space_invite(&invite_id, &authority_event_id)
                }
                Err(error) => {
                    let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        crate::RuntimeDiagnosticErrorClass::INVITES_CLAIMED_PROCESS_EVENT_ID,
                        error.security_failure_diagnostic_class(),
                        false,
                    );
                    RuntimeCommandReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    )
                }
            };
            self.record_invite_admission_attempt(&invite_id, &report, now_unix_ms);
            match report.status {
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied => {
                    processed += 1;
                    self.host
                        .background_enqueue_invite_processed_notification(&invite_id);
                }
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable
                    if matches!(
                        report.reason,
                        Some(
                            crate::RuntimeDiagnosticErrorClass::OWNER_AUTHORITY_REQUIRED
                                | crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED
                                | crate::RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED
                                | crate::RuntimeDiagnosticErrorClass::ADMISSION_CATCH_UP_PENDING
                                | crate::RuntimeDiagnosticErrorClass::JOIN_CONTENT_SEND_PENDING
                        )
                    ) => {}
                crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable => {
                    first_unavailable.get_or_insert(report);
                }
            }
        }
        if let Some(command) = first_unavailable.filter(|_| processed == 0) {
            return RuntimeInviteProcessingReport {
                command,
                durable_transition_count: processed,
            };
        }
        RuntimeInviteProcessingReport::applied(state, processed)
    }

    fn settle_admissions_without_candidate(
        &self,
        due: &[String],
        candidates: &[String],
        now_unix_ms: u64,
    ) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.record_invite_admission_schedule_unavailable();
            return;
        };
        for invite_id in due
            .iter()
            .filter(|invite_id| !candidates.contains(invite_id))
        {
            if let Err(error) = save_invite_admission_settlement(
                store.as_mut(),
                invite_id,
                facets_sync::AttemptReport::ReasonGone(facets_sync::GoneReason::InviteNoLongerOwed),
                None,
                None,
                now_unix_ms,
            ) {
                self.record_invite_rejection_store_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
                    &error,
                );
                return;
            }
        }
    }

    fn record_invite_admission_schedule_unavailable(&self) {
        self.record_invite_rejection_store_failure(
            "invite-membership-admission",
            crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
            &StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            },
        );
    }

    fn record_invite_admission_attempt(
        &self,
        invite_id: &str,
        report: &RuntimeCommandReport,
        now_unix_ms: u64,
    ) {
        let outcome = invite_admission_attempt_report(report);
        let ends = matches!(
            outcome,
            facets_sync::AttemptReport::NotAllowed(_) | facets_sync::AttemptReport::ReasonGone(_)
        );
        let seat_wait = invite_admission_seat_wait(report);
        let relay_retry_after_ms = matches!(
            report.reason,
            Some(
                crate::RuntimeDiagnosticErrorClass::ADMISSION_LEASE_COOL_DOWN
                    | crate::RuntimeDiagnosticErrorClass::ADMISSION_EPOCH_HELD_ON_DEVICE
            )
        )
        .then_some(facets_sync::SCOPE_EPOCH_RESERVATION_TTL_MS);
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.record_invite_admission_schedule_unavailable();
            return;
        };
        let applied = match store.load_invite_authority_record(invite_id) {
            Ok(Some(invite)) if invite.claimed_by_participant_id.is_none() => {
                Ok(Some(facets_sync::AttemptReport::Waiting(
                    facets_sync::Wait::Data(facets_sync::DataWait::InviteeAnswer),
                )))
            }
            Ok(Some(invite)) => claimed_invite_already_applied(store.as_mut(), &invite)
                .map(|applied| applied.then_some(facets_sync::AttemptReport::Delivered)),
            Ok(None) => Ok(Some(facets_sync::AttemptReport::ReasonGone(
                facets_sync::GoneReason::InviteNoLongerOwed,
            ))),
            Err(error) => Err(error),
        };
        let attempt = match applied {
            Ok(Some(
                found @ (facets_sync::AttemptReport::Delivered
                | facets_sync::AttemptReport::ReasonGone(_)),
            )) => found,
            Ok(_) if ends || seat_wait.is_some() => outcome,
            Ok(Some(waiting)) => waiting,
            Ok(None) => outcome,
            Err(error) => {
                self.record_invite_rejection_store_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
                    &error,
                );
                if ends {
                    outcome
                } else {
                    facets_sync::AttemptReport::NotPrepared(
                        facets_sync::RetryReason::LocalStoreFailure,
                    )
                }
            }
        };
        if let Err(error) = save_invite_admission_settlement(
            store.as_mut(),
            invite_id,
            attempt,
            seat_wait,
            relay_retry_after_ms,
            now_unix_ms,
        ) {
            self.record_invite_rejection_store_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
                &error,
            );
        }
    }

    pub fn withdraw_revoked_invites(&self) -> usize {
        match self.authority.required_account_binding() {
            Ok(binding) => self.withdraw_revoked_invites_for_binding(&binding),
            Err(error) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "invite-withdrawal",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_SIGN,
                        error.diagnostic_class(),
                        true,
                    ),
                );
                0
            }
        }
    }

    fn withdraw_revoked_invites_for_binding(&self, binding: &RuntimeAccountBinding) -> usize {
        const MAX_WITHDRAWALS_PER_TICK: usize = 4;
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.record_invite_rejection_store_failure(
                "invite-withdrawal",
                crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                &StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            );
            return 0;
        };
        let invite_ids = store.load_revoked_invite_ids_awaiting_withdrawal(&binding.account_id);
        drop(store);
        let invite_ids = match invite_ids {
            Ok(invite_ids) => invite_ids,
            Err(error) => {
                self.record_invite_rejection_store_failure(
                    "invite-withdrawal",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_STORE,
                    &error,
                );
                return 0;
            }
        };
        let mut withdrawn = 0usize;
        for invite_id in invite_ids.iter().take(MAX_WITHDRAWALS_PER_TICK) {
            match self.persist_invite_withdrawal(binding, invite_id) {
                Ok(()) => {
                    withdrawn += 1;
                    self.diagnostics.record_runtime_operation_transition(
                        crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                            "invite-withdrawal",
                            crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_SIGN,
                            "applied",
                            "account",
                        ),
                    );
                }
                Err(reason) => self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "invite-withdrawal",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_SIGN,
                        reason.diagnostic_class(),
                        reason.is_retryable(),
                    ),
                ),
            }
        }
        withdrawn
    }

    fn claimed_invite_processing_candidates(
        &self,
        space_id: &facets_sync::SpaceId,
        binding: &RuntimeAccountBinding,
        state: LocalRuntimeState,
        now_unix_ms: u64,
    ) -> Result<(Vec<String>, Vec<String>), RuntimeCommandReport> {
        let mut store = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(store) => store,
            Err(()) => {
                return Err(self.claimed_invite_processing_store_failure(
                    state,
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            }
        };
        let due = match store.load_invite_ids_due_for_admission(space_id, now_unix_ms) {
            Ok(due) => due,
            Err(error) => {
                drop(store);
                return Err(self.claimed_invite_processing_store_failure(state, error));
            }
        };
        let invites_result = store
            .load_claimed_invite_authority_summaries_for_inviter_account(&binding.account_id)
            .map(|invites| {
                invites
                    .into_iter()
                    .map(|invite| ClaimedInviteProcessingCandidate {
                        invite_id: invite.invite_id,
                        space_id: invite.space_id,
                        invite_state: invite.invite_state,
                        inviter_account_subject: invite.inviter_binding.account_subject,
                        recipient_account_subject: invite
                            .intended_recipient_binding
                            .account_subject,
                        claimed_by_participant_id: invite.claimed_by_participant_id,
                        claimed_by_device_id: invite.claimed_by_device_id,
                        claimed_by_device_binding_id: invite.claimed_by_device_binding_id,
                        expected_joiner_bootstrap_control_event_id: invite
                            .expected_joiner_bootstrap_control_event_id,
                    })
                    .collect::<Vec<_>>()
            });
        let invites = match invites_result {
            Ok(invites) => invites,
            Err(error) => {
                drop(store);
                return Err(self.claimed_invite_processing_store_failure(state, error));
            }
        };
        let mut invite_ids = Vec::new();
        for invite in invites {
            if !matches!(
                invite.invite_state,
                InviteState::Claimed | InviteState::PreAdmitted
            ) {
                continue;
            }
            if invite.space_id != space_id.as_str() || !due.contains(&invite.invite_id) {
                continue;
            }
            if invite.inviter_account_subject != binding.account_id {
                continue;
            }
            let already_processed = match claimed_invite_already_applied(store.as_mut(), &invite) {
                Ok(already_processed) => already_processed,
                Err(error) => {
                    drop(store);
                    return Err(self.claimed_invite_processing_store_failure(state, error));
                }
            };
            if !already_processed || invite.expected_joiner_bootstrap_control_event_id.is_none() {
                invite_ids.push(invite.invite_id);
            }
        }
        let mut ordered = due
            .iter()
            .filter(|invite_id| invite_ids.contains(invite_id))
            .cloned()
            .collect::<Vec<_>>();
        ordered.dedup();
        Ok((ordered, due))
    }

    fn record_invite_admission_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        reason: &InviteAdmissionRefusal,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "invite-membership-admission",
            stage,
            reason.diagnostic_class(),
            reason.is_retryable(),
        );
    }

    fn claimed_invite_processing_store_failure(
        &self,
        state: LocalRuntimeState,
        error: StoreError,
    ) -> RuntimeCommandReport {
        let error = crate::RuntimeStoreAccessError::Store(error);
        self.diagnostics.record_runtime_local_failure(
            "invite-membership-admission",
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            {
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    &error,
                );
                error.diagnostic_class()
            },
            error.diagnostic_retryable(),
        );
        RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
        )
    }
}

pub fn envelope_crypto_error_diagnostic_class(
    error: &facets_crypto::EnvelopeCryptoError,
) -> crate::RuntimeDiagnosticErrorClass {
    crate::diagnostics::runtime_envelope_crypto_error_class(error)
}

fn signed_invite_envelope_error_diagnostic_class(
    error: facets_crypto::SignedInviteEnvelopeError,
) -> crate::RuntimeDiagnosticErrorClass {
    crate::diagnostics::runtime_signed_invite_envelope_error_class(&error)
}

pub(super) fn relay_claim_package_failure_is_invite_local(reason: Option<&'static str>) -> bool {
    matches!(
        reason,
        Some(
            "owner-authority-required"
                | "admission-catch-up-pending"
                | "invite-required"
                | "invite-invalid"
                | "invite-expired"
                | "invite-revoked"
                | "invite-denied"
                | "invite-unavailable"
                | "invite-envelope-source-missing"
                | "invite-envelope-source-invalid"
                | "claimant-display-capsule-unopenable"
                | "invite-claim-package-fetch-not-found"
                | "invite-claim-package-fetch-denied"
                | "identity-assertion-invalid"
                | "trust-pin-quarantined"
                | "member-limit-exceeded"
        )
    )
}

pub(super) fn invite_relay_reason_from_cloud_config_error(
    error: RuntimeCloudRelayConfigError,
) -> InviteAdmissionRefusal {
    match error {
        RuntimeCloudRelayConfigError::MissingRelayConfig
        | RuntimeCloudRelayConfigError::RelayConfig(_)
        | RuntimeCloudRelayConfigError::CloudSession(_) => InviteAdmissionRefusal::RelayUnavailable,
        RuntimeCloudRelayConfigError::AccountVerification(error) => error.into(),
    }
}

pub struct ClaimedInviteAuthorityInput<'a> {
    invite_id: &'a str,
    space_id: &'a facets_sync::SpaceId,
    recipient_account_subject: Option<&'a str>,
    claimed_by_participant_id: Option<&'a str>,
    claimed_by_device_id: Option<&'a str>,
    claimed_by_device_binding_id: Option<&'a str>,
}

impl<'a> From<&'a ClaimedInviteProcessingCandidate> for ClaimedInviteAuthorityInput<'a> {
    fn from(invite: &'a ClaimedInviteProcessingCandidate) -> Self {
        Self {
            invite_id: &invite.invite_id,
            space_id: &invite.space_id,
            recipient_account_subject: invite.recipient_account_subject.as_deref(),
            claimed_by_participant_id: invite.claimed_by_participant_id.as_deref(),
            claimed_by_device_id: invite.claimed_by_device_id.as_deref(),
            claimed_by_device_binding_id: invite.claimed_by_device_binding_id.as_deref(),
        }
    }
}

impl<'a> From<&'a facets_store::StoredInviteAuthorityRecord> for ClaimedInviteAuthorityInput<'a> {
    fn from(invite: &'a facets_store::StoredInviteAuthorityRecord) -> Self {
        Self {
            invite_id: &invite.invite_id,
            space_id: &invite.space_id,
            recipient_account_subject: invite.intended_recipient_binding.account_subject.as_deref(),
            claimed_by_participant_id: invite.claimed_by_participant_id.as_deref(),
            claimed_by_device_id: invite.claimed_by_device_id.as_deref(),
            claimed_by_device_binding_id: invite.claimed_by_device_binding_id.as_deref(),
        }
    }
}

impl<'a> From<&'a facets_store::StoredClaimedInviteAuthoritySummary>
    for ClaimedInviteAuthorityInput<'a>
{
    fn from(invite: &'a facets_store::StoredClaimedInviteAuthoritySummary) -> Self {
        Self {
            invite_id: &invite.invite_id,
            space_id: &invite.space_id,
            recipient_account_subject: invite.intended_recipient_binding.account_subject.as_deref(),
            claimed_by_participant_id: invite.claimed_by_participant_id.as_deref(),
            claimed_by_device_id: invite.claimed_by_device_id.as_deref(),
            claimed_by_device_binding_id: invite.claimed_by_device_binding_id.as_deref(),
        }
    }
}

pub fn claimed_invite_already_applied<'a>(
    store: &mut dyn crate::LocalRuntimeStore,
    invite: impl Into<ClaimedInviteAuthorityInput<'a>>,
) -> Result<bool, StoreError> {
    let invite = invite.into();
    if super::grant_provenance::authority_grant_source_already_applied(
        store,
        invite.space_id,
        AuthorityGrantSourceKind::InviteClaim,
        invite.invite_id,
    )? {
        return Ok(true);
    }

    claimed_invite_authority_material_matches(store, invite)
}

pub(super) fn claimed_invite_authority_material_matches<'a>(
    store: &mut dyn crate::LocalRuntimeStore,
    invite: impl Into<ClaimedInviteAuthorityInput<'a>>,
) -> Result<bool, StoreError> {
    let invite = invite.into();
    let Some(recipient_account_subject) = invite.recipient_account_subject else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    let Some(participant_id) = invite.claimed_by_participant_id else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    if invite.claimed_by_device_id.is_none() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    }
    let Some(device_binding_id) = invite.claimed_by_device_binding_id else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };

    let Some(member) = store.load_space_member_authority_record(invite.space_id, participant_id)?
    else {
        return Ok(false);
    };
    let Some(device) = store
        .load_space_device_authority_records(invite.space_id)?
        .into_iter()
        .find(|device| {
            device.device_binding_id == device_binding_id
                && device.participant_id == participant_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epochs_match(
                    device.admitted_at_epoch,
                    member.granted_at_epoch,
                )
        })
    else {
        return Ok(false);
    };
    Ok(member.account_subject == recipient_account_subject
        && device.participant_id == participant_id
        && device.account_subject == recipient_account_subject
        && device.device_binding_id == device_binding_id)
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(crate) fn orchestrate_claimed_space_invite(
        &self,
        invite_id: &str,
        authority_event_id: &str,
    ) -> RuntimeCommandReport {
        self.orchestrate_claimed_space_invite_at_base_url(invite_id, authority_event_id, None)
    }

    fn orchestrate_claimed_space_invite_at_base_url(
        &self,
        invite_id: &str,
        authority_event_id: &str,
        relay_base_url: Option<&str>,
    ) -> RuntimeCommandReport {
        let Ok(state) = self.authority.lock_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        let state = match state.provider_available_or_lock_state(self.host) {
            Ok(state) => state,
            Err((state, reason)) => {
                return RuntimeCommandReport::unavailable(state, reason.diagnostic_class());
            }
        };
        if *state == LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            );
        }
        if *state == LocalRuntimeState::Error {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
            );
        }
        let state_snapshot = *state;
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return RuntimeCommandReport::unavailable(state_snapshot, error.diagnostic_class());
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return RuntimeCommandReport::unavailable(state_snapshot, error.diagnostic_class());
        }
        let context = match self.host.current_context() {
            Ok(context) => context,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    error.security_failure_diagnostic_class(),
                );
            }
        };
        drop(state);
        match self.settle_recorded_invite_admission(
            &binding,
            &context.device_binding_id,
            invite_id,
            authority_event_id,
            relay_base_url,
        ) {
            Ok(()) => RuntimeCommandReport::applied(state_snapshot),
            Err(reason) => {
                RuntimeCommandReport::unavailable(state_snapshot, reason.diagnostic_class())
            }
        }
    }

    pub(crate) fn settle_recorded_invite_admission(
        &self,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        invite_id: &str,
        authority_event_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<(), InviteAdmissionRefusal> {
        let rejected_invite = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => return Err(InviteAdmissionRefusal::StoreUnavailable),
            };
            match store.load_invite_admission_rejection(invite_id) {
                Ok(Some(_)) => match store.load_invite_authority_record(invite_id) {
                    Ok(invite) => invite,
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_REJECTED_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                        return Err(InviteAdmissionRefusal::StoreUnavailable);
                    }
                },
                Ok(None) => None,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_REJECTION_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return Err(InviteAdmissionRefusal::StoreUnavailable);
                }
            }
        };
        if let Some(invite) = rejected_invite {
            if invite.inviter_binding.account_subject != binding.account_id {
                return Err(InviteAdmissionRefusal::OwnerAuthorityRequired);
            }
            if invite.invite_state != InviteState::Denied {
                self.compensate_rejected_invite_admission(&invite)?;
            }
            return Err(InviteAdmissionRefusal::InviteRequired);
        }
        let admission_invite = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => match store.load_invite_authority_record(invite_id) {
                Ok(Some(invite)) => invite,
                Ok(None) => return Err(InviteAdmissionRefusal::InviteInvalid),
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_ADMISSION_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return Err(InviteAdmissionRefusal::StoreUnavailable);
                }
            },
            Err(()) => return Err(InviteAdmissionRefusal::StoreUnavailable),
        };
        self.settle_invite_admission_at_the_relay(
            binding,
            current_device_binding_id,
            admission_invite,
            authority_event_id,
            relay_base_url,
        )
    }

    pub(crate) fn settle_invite_admission_at_the_relay(
        &self,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        admission_invite: facets_store::StoredInviteAuthorityRecord,
        authority_event_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<(), InviteAdmissionRefusal> {
        let invite_id = admission_invite.invite_id.clone();
        let invite_id = invite_id.as_str();
        let admission_timing = self.diagnostics.begin_runtime_admission_timing(invite_id);
        if self.host.sync_egress_stopped() {
            return Err(InviteAdmissionRefusal::Gate(
                crate::SyncGateRefusal::SyncServiceUnavailable,
            ));
        }
        let staged_candidate = match self.host.staged_atomic_admission_for_source(
            &admission_invite.space_id,
            AuthorityGrantSourceKind::InviteClaim,
            invite_id,
        ) {
            Ok(candidate) => candidate,
            Err(reason) => {
                return Err(reason);
            }
        };
        if let Some(candidate) = staged_candidate {
            let [artifact] = candidate.sync_transition.artifact_uploads.as_slice() else {
                return Err(InviteAdmissionRefusal::OpenmlsArtifactInvalid);
            };
            let Some(welcome_bytes) = artifact.welcome_bytes.clone() else {
                return Err(InviteAdmissionRefusal::OpenmlsArtifactInvalid);
            };
            let finalized_authority = candidate.sync_transition.authority.clone();
            let result = InviteClaimResult {
                invite: admission_invite.clone(),
                authority: None,
                member: None,
                device: None,
                provenance: None,
                welcome_bytes,
                commit_bytes: artifact.commit_bytes.clone(),
            };
            let post_commit_evidence = facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::ClaimedInvitePostCommitEvidence::for_staged_candidate(
                admission_invite,
                finalized_authority.authority.authority_frontier_id.clone(),
            );
            let settled_roster = match self.timed_staged_atomic_admission_settlement(
                invite_id,
                binding,
                &candidate.reconciliation_job,
                relay_base_url,
            ) {
                Ok(roster) => roster,
                Err(reason) => {
                    self.record_invite_admission_failure(
                        crate::RuntimeDiagnosticStage::ADMISSION_STAGED_SETTLEMENT,
                        &reason,
                    );
                    if let Err(failure) = self.host.settle_rejected_atomic_admission_candidate(
                        &candidate.reconciliation_job.job_id,
                        &reason,
                    ) {
                        self.record_invite_admission_failure(
                            crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_RETENTION,
                            &failure,
                        );
                        return Err(failure);
                    }
                    return Err(reason);
                }
            };
            return self.finalize_atomic_claimed_invite_settlement(
                &result,
                &finalized_authority,
                post_commit_evidence,
                settled_roster,
            );
        }
        let preparation_timing = self.diagnostics.admission_stage(
            invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Preparation,
        );
        let transition = match self.host.prepare_claimed_invite_admission(
            self.store,
            binding,
            current_device_binding_id,
            invite_id,
        ) {
            Ok(transition) => transition,
            Err(error) => {
                let already_recorded = error.diagnostic_already_recorded();
                let reason = InviteAdmissionRefusal::from(error);
                if !already_recorded {
                    self.record_invite_admission_failure(
                        crate::RuntimeDiagnosticStage::ADMISSION_CRYPTO_TRANSITION,
                        &reason,
                    );
                }
                return Err(reason);
            }
        };
        drop(preparation_timing);
        let Some(transition) = transition else {
            let staged_invite = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(mut store) => match store.load_invite_authority_record(invite_id) {
                    Ok(invite) => invite,
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_STAGED_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                        return Err(InviteAdmissionRefusal::StoreUnavailable);
                    }
                },
                Err(()) => return Err(InviteAdmissionRefusal::StoreUnavailable),
            };
            if let Some(staged_invite) = staged_invite {
                let staged_candidate = self.host.staged_atomic_admission_for_source(
                    &staged_invite.space_id,
                    AuthorityGrantSourceKind::InviteClaim,
                    invite_id,
                )?;
                if let Some(candidate) = staged_candidate {
                    let [artifact] = candidate.sync_transition.artifact_uploads.as_slice() else {
                        return Err(InviteAdmissionRefusal::OpenmlsArtifactInvalid);
                    };
                    let Some(welcome_bytes) = artifact.welcome_bytes.clone() else {
                        return Err(InviteAdmissionRefusal::OpenmlsArtifactInvalid);
                    };
                    let finalized_authority = candidate.sync_transition.authority.clone();
                    let result = InviteClaimResult {
                        invite: staged_invite.clone(),
                        authority: None,
                        member: None,
                        device: None,
                        provenance: None,
                        welcome_bytes,
                        commit_bytes: artifact.commit_bytes.clone(),
                    };
                    let post_commit_evidence = facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::ClaimedInvitePostCommitEvidence::for_staged_candidate(
                        staged_invite,
                        finalized_authority.authority.authority_frontier_id.clone(),
                    );
                    let settled_roster = match self.timed_staged_atomic_admission_settlement(
                        invite_id,
                        binding,
                        &candidate.reconciliation_job,
                        relay_base_url,
                    ) {
                        Ok(roster) => roster,
                        Err(reason) => {
                            self.host.settle_rejected_atomic_admission_candidate(
                                &candidate.reconciliation_job.job_id,
                                &reason,
                            )?;
                            return Err(reason);
                        }
                    };
                    return self.finalize_atomic_claimed_invite_settlement(
                        &result,
                        &finalized_authority,
                        post_commit_evidence,
                        settled_roster,
                    );
                }
            }
            let processed = self
                .host
                .processed_claimed_invite_result(self.store, invite_id)?;
            if processed
                .invite
                .membership_active_observed_at_unix_ms
                .is_some()
            {
                admission_timing.discard();
                let marker = self
                    .host
                    .claimed_invite_join_bootstrap_repair_input(self.store, invite_id)?;
                if let Some(marker) = marker {
                    if self.persist_joiner_marker_after_join_bundles_sent(invite_id, &marker)?
                        == facets_runtime_foundation::JoinBundleSendRequestOutcome::Pending
                    {
                        return Err(InviteAdmissionRefusal::JoinContentSendPending);
                    }
                }
                return Ok(());
            }
            let authority_record = match processed.authority.as_ref() {
                Some(authority) => authority,
                None => return Err(InviteAdmissionRefusal::SyncAuthorityRequired),
            };
            let persisted_epoch = self.claimed_invite_persisted_epoch(
                &authority_record.sync_scope_id,
                &authority_record.sync_stream_id,
                authority_record.accepted_epoch,
            )?;
            let Some(authority_frontier_id) = authority_record.last_authority_event_id.as_deref()
            else {
                return Err(InviteAdmissionRefusal::SyncAuthorityRequired);
            };
            let marker = self.host.finalize_relay_settled_claimed_invite(
                self.store,
                invite_id,
                authority_frontier_id,
                &persisted_epoch,
            )?;
            self.persist_joiner_marker_after_join_bundles_sent(invite_id, &marker)?;
            return Ok(());
        };
        let (result, epoch_transition, next_authority, grant_evidence, post_commit_evidence) =
            transition.into_claimed_commit_parts();
        let admission_base_epoch = next_authority
            .authority
            .accepted_epoch
            .checked_sub(1)
            .ok_or(InviteAdmissionRefusal::NumericRange)?;
        let preflight_timing = self.diagnostics.admission_stage(
            invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Preflight,
        );
        let preflight = self.host.preflight_claimed_invite_relay_admission(
            binding,
            &admission_invite,
            relay_base_url,
        );
        drop(preflight_timing);
        if let Err(reason) = preflight {
            self.record_invite_admission_failure(crate::RuntimeDiagnosticStage::PREFLIGHT, &reason);
            return Err(reason);
        }
        let reserve_timing = self.diagnostics.admission_stage(
            invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Reserve,
        );
        let sibling_key_packages = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                InviteAdmissionRefusal::from(crate::RuntimeStoreAccessError::from(error))
            })?
            .load_invite_claim_sibling_devices(invite_id)
            .map_err(|error| {
                InviteAdmissionRefusal::from(crate::RuntimeStoreAccessError::from(error))
            })?
            .into_iter()
            .map(|sibling| (sibling.device_id, sibling.key_package_bytes))
            .collect::<Vec<_>>();
        let target_device_labels = sibling_key_packages
            .iter()
            .map(|(device_id, _)| device_id.as_str())
            .chain(result.invite.claimed_by_device_id.as_deref())
            .collect::<Vec<_>>();
        let admission_mutation_id = facets_crypto::membership_client_mutation_id(
            "invite-admission",
            result.invite.space_id.as_str(),
            admission_base_epoch,
            &target_device_labels,
        );
        let admission_lease = match self.host.reserve_atomic_admission_epoch(
            binding,
            &admission_invite.space_id,
            admission_base_epoch,
            &admission_mutation_id,
            relay_base_url,
        ) {
            Ok(lease) => lease,
            Err(reason) => {
                self.record_invite_admission_failure(
                    crate::RuntimeDiagnosticStage::ADMISSION_EPOCH_RESERVE,
                    &reason,
                );
                return Err(reason);
            }
        };
        drop(reserve_timing);
        let author_seal_timing = self.diagnostics.admission_stage(
            invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::AuthorSeal,
        );

        let staged_candidate = self.host.staged_atomic_admission_for_source(
            &result.invite.space_id,
            AuthorityGrantSourceKind::InviteClaim,
            &result.invite.invite_id,
        )?;
        if let Some(candidate) = staged_candidate {
            drop(author_seal_timing);
            let finalized_authority = candidate.sync_transition.authority.clone();
            let reconciliation_job = candidate.reconciliation_job;
            let settled_roster = match self.timed_staged_atomic_admission_settlement(
                invite_id,
                binding,
                &reconciliation_job,
                relay_base_url,
            ) {
                Ok(roster) => roster,
                Err(reason) => {
                    self.host.settle_rejected_atomic_admission_candidate(
                        &reconciliation_job.job_id,
                        &reason,
                    )?;
                    return Err(reason);
                }
            };
            return self.finalize_atomic_claimed_invite_settlement(
                &result,
                &finalized_authority,
                post_commit_evidence,
                settled_roster,
            );
        }

        let grant_provenance = claimed_invite_grant_provenance(
            &result,
            &next_authority,
            &grant_evidence,
            authority_event_id,
        )?;

        let (
            Some(claimed_participant_id),
            Some(claimed_device_id),
            Some(claimed_key_package_bytes),
        ) = (
            result.invite.claimed_by_participant_id.as_deref(),
            result.invite.claimed_by_device_id.as_deref(),
            result.invite.key_package_bytes.as_ref(),
        )
        else {
            return Err(InviteAdmissionRefusal::InviteInvalid);
        };
        let target_member_registration_commitment = match self.host.with_host_local_root(|root| {
            let token = facets_crypto::space_member_registration_token(root, invite_id);
            facets_crypto::space_member_registration_commitment(token.as_ref())
        }) {
            Ok(commitment) => commitment,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_ADMISSION,
                    error.reason.diagnostic_class(),
                    false,
                );
                None
            }
        }
        .map(facets_sync::SpaceMemberRegistrationCommitment)
        .ok_or(InviteAdmissionRefusal::AccountBindingRequired)?;
        let author = self
            .host
            .current_local_surface_grant(&result.invite.space_id)?;
        let staged = self.host.stage_atomic_admission_candidate(
            facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::AtomicAdmissionAuthoring::from_invite_admission_authoring_inputs(binding,
&result.invite.space_id,
epoch_transition,
next_authority,
grant_provenance,
result.commit_bytes.clone(),
result.welcome_bytes.clone(),
claimed_participant_id,
claimed_device_id,
claimed_key_package_bytes.clone(),
sibling_key_packages,
admission_lease),
            |finalized_authority, now_unix_ms| {
                crate::invites::claimed_invite_relay_settlement::claimed_invite_reconciliation_job(
                    binding,
                    &author,
                    &result,
                    finalized_authority,
                    target_member_registration_commitment,
                    Some(self.invite_admission_delivery(
                        &result.invite,
                        finalized_authority.authority.accepted_epoch,
                        &result.welcome_bytes,
                    )?),
                    admission_mutation_id.clone(),
                    now_unix_ms,
                )
            },
        )?;
        let (finalized_authority, reconciliation_job) = staged.into_staged_admission_projection();
        drop(author_seal_timing);
        let settled_roster = match self.timed_staged_atomic_admission_settlement(
            invite_id,
            binding,
            &reconciliation_job,
            relay_base_url,
        ) {
            Ok(roster) => roster,
            Err(reason) => {
                self.host.settle_rejected_atomic_admission_candidate(
                    &reconciliation_job.job_id,
                    &reason,
                )?;
                return Err(reason);
            }
        };
        self.finalize_atomic_claimed_invite_settlement(
            &result,
            &finalized_authority,
            post_commit_evidence,
            settled_roster,
        )
    }
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn timed_staged_atomic_admission_settlement(
        &self,
        invite_id: &str,
        binding: &RuntimeAccountBinding,
        job: &facets_store::NewSpaceMembershipReconciliationJob,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, InviteAdmissionRefusal> {
        let _settlement_timing = self.diagnostics.admission_stage(
            invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Settlement,
        );
        self.host
            .settle_staged_atomic_admission(binding, job, relay_base_url)
    }

    fn finalize_atomic_claimed_invite_settlement(
        &self,
        result: &InviteClaimResult,
        finalized_authority: &NewSyncAuthorityState,
        post_commit_evidence: facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::ClaimedInvitePostCommitEvidence,
        settled_roster: facets_sync::SpaceMembershipRosterResponse,
    ) -> Result<(), InviteAdmissionRefusal> {
        let accepted_timing = self.diagnostics.admission_stage(
            &result.invite.invite_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Accepted,
        );
        if self
            .host
            .persist_space_membership_relay_roster_projection(&settled_roster)
            .is_err()
        {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        }
        let persisted_epoch = self.claimed_invite_persisted_epoch(
            &finalized_authority.authority.scope_id,
            &finalized_authority.authority.stream_id,
            finalized_authority.authority.accepted_epoch,
        )?;
        let marker = self.host.complete_claimed_invite_post_reconciliation(
            self.store,
            post_commit_evidence,
            &persisted_epoch,
        )?;
        if marker.invite_id() != result.invite.invite_id {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        }
        self.persist_joiner_marker_after_join_bundles_sent(&result.invite.invite_id, &marker)?;
        drop(accepted_timing);
        self.diagnostics.finish_runtime_admission_timing(
            &result.invite.invite_id,
            finalized_authority.authority.accepted_epoch,
        );
        Ok(())
    }

    fn persist_joiner_marker_after_join_bundles_sent(
        &self,
        invite_id: &str,
        marker: &facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::JoinBootstrapMarkerInput,
    ) -> Result<facets_runtime_foundation::JoinBundleSendRequestOutcome, InviteAdmissionRefusal>
    {
        let store_refusal = |error: StoreError| {
            InviteAdmissionRefusal::from(crate::RuntimeStoreAccessError::from(error))
        };
        let (invite, admission_epoch) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?;
            let invite = store
                .load_invite_authority_record(invite_id)
                .map_err(store_refusal)?
                .ok_or(InviteAdmissionRefusal::InviteRequired)?;
            let admission_epoch = store
                .load_authority_grant_provenance_records(&invite.space_id)
                .map_err(store_refusal)?
                .into_iter()
                .find(|record| {
                    record.source_kind == AuthorityGrantSourceKind::InviteClaim
                        && record.source_record_id == invite_id
                })
                .map(|record| record.accepted_epoch)
                .ok_or(InviteAdmissionRefusal::InvalidAuthorityState)?;
            (invite, admission_epoch)
        };
        let key = facets_runtime_foundation::JoinBundleSendKey {
            space_id: invite.space_id.clone(),
            target_epoch: admission_epoch,
        };
        let recipient = invite
            .intended_recipient_binding
            .claim_handle
            .as_deref()
            .and_then(|handle| handle.strip_prefix("email:"))
            .map(str::to_string);
        let outcome = self
            .host
            .request_join_bundle_send(key.clone(), recipient)
            .map_err(store_refusal)?;
        if outcome == facets_runtime_foundation::JoinBundleSendRequestOutcome::Sent {
            self.persist_expected_joiner_bootstrap_control_event_id(
                marker.invite_id(),
                marker.authority_frontier_id(),
            )?;
            self.host.forget_join_bundle_send(&key);
        }
        if outcome == facets_runtime_foundation::JoinBundleSendRequestOutcome::Ended {
            self.host.forget_join_bundle_send(&key);
        }
        Ok(outcome)
    }

    fn claimed_invite_persisted_epoch(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<facets_store::StoredSyncKeyingEpoch, InviteAdmissionRefusal> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            InviteAdmissionRefusal::StoreUnavailable
        })?;
        store
            .load_sync_keying_epoch(scope_id, stream_id, epoch)
            .map_err(|_| InviteAdmissionRefusal::StoreUnavailable)?
            .ok_or(InviteAdmissionRefusal::SyncKeyingRequired)
    }
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn inviter_envelope_source(
        &self,
        invite: &facets_store::StoredInviteAuthorityRecord,
    ) -> Result<Vec<u8>, crate::RuntimeDiagnosticErrorClass> {
        let Some(claim_handle) = invite.intended_recipient_binding.claim_handle.as_deref() else {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITER_ENVELOPE_SOURCE_VALIDATE,
                    crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_INVALID,
                ),
            );
            return Err(crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_INVALID);
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE);
        };
        let Ok(uploads) = store.list_invite_relay_package_uploads_for_invite(&invite.invite_id)
        else {
            return Err(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE);
        };
        drop(store);
        let mut envelope_uploads = uploads
            .into_iter()
            .filter(|upload| upload.package_kind == InviteRelayPackageUploadKind::Envelope);
        let Some(envelope_upload) = envelope_uploads.next() else {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITER_ENVELOPE_SOURCE_LOAD,
                    crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_MISSING,
                ),
            );
            return Err(crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_MISSING);
        };
        if envelope_uploads.next().is_some()
            || envelope_upload.invite_id != invite.invite_id
            || envelope_upload.recipient_claim_handle.as_deref() != Some(claim_handle)
            || envelope_upload.package_bytes.is_empty()
        {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITER_ENVELOPE_SOURCE_VALIDATE,
                    crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_INVALID,
                ),
            );
            return Err(crate::RuntimeDiagnosticErrorClass::INVITE_ENVELOPE_SOURCE_INVALID);
        }
        Ok(envelope_upload.package_bytes)
    }

    pub(crate) fn process_next_claim_package_from_relay<T>(
        &self,
        relay: &mut T,
        invite_id: &str,
        claim_authority_event_id: &str,
        process_authority_event_id: &str,
    ) -> ProcessDeliveredClaimPackageReport
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError>
            + crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        if invite_id.trim().is_empty()
            || claim_authority_event_id.trim().is_empty()
            || process_authority_event_id.trim().is_empty()
        {
            return ProcessDeliveredClaimPackageReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                Vec::new(),
            );
        }
        let state = self.authority.state();
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                Vec::new(),
            );
        };
        let invite = store.load_invite_authority_record(invite_id);
        drop(store);
        let invite = match invite {
            Ok(Some(invite)) => invite,
            Ok(None) => {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
                    Vec::new(),
                );
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_NEXT_CLAIM_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    Vec::new(),
                );
            }
        };
        let delivered_envelope_package_bytes = match self.inviter_envelope_source(&invite) {
            Ok(bytes) => bytes,
            Err(reason) => {
                return ProcessDeliveredClaimPackageReport::unavailable(state, reason, Vec::new());
            }
        };
        self.process_claim_mailbox(
            relay,
            invite_id,
            delivered_envelope_package_bytes,
            invite.invite_state == InviteState::Pending,
            claim_authority_event_id,
            process_authority_event_id,
        )
    }

    fn process_claim_mailbox<T>(
        &self,
        relay: &mut T,
        invite_id: &str,
        delivered_envelope_package_bytes: Vec<u8>,
        claim_route: bool,
        claim_authority_event_id: &str,
        process_authority_event_id: &str,
    ) -> ProcessDeliveredClaimPackageReport
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError>
            + crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        let state = self.authority.state();
        let owner = match self.host.with_host_local_root(|root| {
            crate::InviteEnvelopeOwnerKeyring::from_local_root(root).owner_secret(invite_id)
        }) {
            Ok(owner) => owner,
            Err(error) => {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    error.reason.diagnostic_class(),
                    Vec::new(),
                );
            }
        };
        let claim_packages = match relay.invite_claim_packages_for_envelope(&owner, invite_id) {
            Ok(packages) => packages,
            Err(error) => {
                let reason = error.invite_claim_fetch_reason();
                self.diagnostics.record_runtime_operation_error(
                    crate::RuntimeOperationErrorDiagnostic::from_relay_failure(
                        crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_FETCH,
                        &error,
                    ),
                );
                return ProcessDeliveredClaimPackageReport::unavailable(state, reason, Vec::new());
            }
        };
        let Some(claim_package) = claim_packages.into_iter().next() else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
                Vec::new(),
            );
        };
        let Ok(claimed_at_unix_ms) = u64::try_from(claim_package.uploaded_at_unix_ms) else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                Vec::new(),
            );
        };
        let sibling_devices = if claim_route {
            match self.claimant_sibling_devices(
                relay,
                &owner,
                invite_id,
                &claim_package.package_bytes,
            ) {
                Ok(siblings) => siblings,
                Err(reason) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        reason.diagnostic_class(),
                        Vec::new(),
                    );
                }
            }
        } else {
            Vec::new()
        };
        self.process_delivered_claim_package(ProcessDeliveredClaimPackageRequest {
            invite_id: invite_id.to_string(),
            delivered_envelope_package_bytes,
            claim_package_bytes: claim_package.package_bytes,
            claimed_at_unix_ms,
            claim_authority_event_id: claim_authority_event_id.to_string(),
            process_authority_event_id: process_authority_event_id.to_string(),
            sibling_devices,
        })
    }

    fn claimant_sibling_devices<T>(
        &self,
        relay: &mut T,
        owner: &crate::InviteEnvelopeOwnerSecret,
        invite_id: &str,
        claim_package_bytes: &[u8],
    ) -> Result<Vec<facets_store::InvitedSiblingDevice>, InviteAdmissionRefusal>
    where
        T: crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let claim = facets_crypto::parse_cross_account_claim_package(claim_package_bytes)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_DELIVERED_CLAIM_SIBLINGS_PARSE,
                    crate::RuntimeDiagnosticErrorClass::invites_cross_account_claim_diagnostic_class(
                        error,
                    ),
                    false,
                );
                InviteAdmissionRefusal::InviteInvalid
            })?;
        let claimant = facets_crypto::unverified_identity_from_openmls_key_package(
            &claim.claimant_key_package_bytes,
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            InviteAdmissionRefusal::KeyPackageIdentityInvalid
        })?;
        let verified = self
            .host
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                &claim.claimant_identity_assertion_bytes,
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
            )
            .map_err(InviteAdmissionRefusal::from)?;
        let headers = self
            .host
            .current_relay_control_plane_headers::<facets_sync::RelayClientError>()
            .map_err(|error| InviteAdmissionRefusal::from(error.refusal()))?;
        let consumed = self.consume_claimant_sibling_key_packages(
            relay,
            &headers,
            owner,
            &verified.facets_account_id,
            invite_id,
            &claimant.device_id,
        )?;
        let registration_token = self
            .host
            .with_host_local_root(|root| {
                facets_crypto::space_member_registration_token(root, invite_id)
            })
            .map_err(|unavailable| {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        unavailable.reason.diagnostic_class(),
                    ),
                );
                InviteAdmissionRefusal::LocalUnlockRequired
            })?;
        super::issuance_admission::invited_sibling_devices(
            self.diagnostics,
            &verified.facets_account_id,
            &verified,
            registration_token.as_ref(),
            consumed
                .into_iter()
                .filter(|consumed| consumed.device_id != claimant.device_id),
        )
    }

    pub fn process_delivered_claim_package(
        &self,
        request: ProcessDeliveredClaimPackageRequest,
    ) -> ProcessDeliveredClaimPackageReport {
        self.process_delivered_claim_package_at_base_url(request)
    }

    fn process_delivered_claim_package_at_base_url(
        &self,
        request: ProcessDeliveredClaimPackageRequest,
    ) -> ProcessDeliveredClaimPackageReport {
        let completed_steps = Vec::new();
        if !self
            .host
            .delivered_claim_package_request_is_complete(&request)
        {
            return ProcessDeliveredClaimPackageReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                completed_steps,
            );
        }
        if let Err(error) = self.host.ensure_local_store_open() {
            return ProcessDeliveredClaimPackageReport::unavailable(
                self.authority.state(),
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        &error,
                    );
                    error.diagnostic_class()
                },
                completed_steps,
            );
        }
        let state = self.authority.state();
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    error.diagnostic_class(),
                    completed_steps,
                );
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                error.diagnostic_class(),
                completed_steps,
            );
        }
        if let Err(error) = self.host.current_context() {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                error.security_failure_diagnostic_class(),
                completed_steps,
            );
        }

        let claimant_profile_key = match facets_crypto::parse_cross_account_claim_package(
            &request.claim_package_bytes,
        ) {
            Ok(package) if package.claimant_profile_key_capsule.is_empty() => Vec::new(),
            Ok(package) => {
                let authority_generation =
                    match self.store.main_store_handle_lock().map_err(|error| {
                        self.diagnostics
                            .record_runtime_operation_error(error.diagnostic());
                    }) {
                        Ok(mut store) => {
                            match store.load_account_authority_generation(&binding.account_id) {
                                Ok(generation) if generation > 0 => generation,
                                _ => {
                                    return ProcessDeliveredClaimPackageReport::unavailable(
                                        state,
                                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                        completed_steps,
                                    );
                                }
                            }
                        }
                        Err(()) => {
                            return ProcessDeliveredClaimPackageReport::unavailable(
                                state,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                completed_steps,
                            );
                        }
                    };
                let opened = self.host.with_host_local_root(|local_root| {
                    facets_crypto::open_invite_capsule(
                        local_root,
                        facets_crypto::OpenInviteCapsuleRequest {
                            routing: facets_crypto::InviteCapsuleRouting {
                                envelope_id: request.invite_id.clone(),
                                recipient_account_id: binding.account_id.clone(),
                                recipient_claim_handle: super::PROFILE_KEY_CAPSULE_CLAIM_HANDLE
                                    .to_string(),
                                recipient_authority_generation: authority_generation,
                            },
                            sealed_capsule_bytes: package.claimant_profile_key_capsule,
                        },
                    )
                });

                match opened {
                    Ok(Ok(bytes)) if bytes.len() == facets_crypto::PROFILE_KEY_BYTES => {
                        bytes.to_vec()
                    }
                    _ => {
                        return ProcessDeliveredClaimPackageReport::unavailable(
                            state,
                            crate::RuntimeDiagnosticErrorClass::CLAIMANT_PROFILE_KEY_INVALID,
                            completed_steps,
                        );
                    }
                }
            }
            Err(error) => {
                self.diagnostics
                        .record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            crate::RuntimeDiagnosticErrorClass::INVITES_DELIVERED_CLAIM_PARSE,
                            crate::RuntimeDiagnosticErrorClass::invites_cross_account_claim_diagnostic_class(error),
                            false,
                        );
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
        };
        self.host.process_delivered_claim_package_validated(
            self.store,
            state,
            &binding,
            request,
            claimant_profile_key,
            completed_steps,
        )
    }
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn process_relay_claim_packages_for_current_authority_for_test(
        &self,
    ) -> RuntimeInviteProcessingReport {
        self.process_relay_claim_packages_for_current_authority()
    }
    #[cfg(feature = "test-support")]
    pub fn orchestrate_claimed_space_invite_for_test(
        &self,
        invite_id: &str,
        authority_event_id: &str,
    ) -> RuntimeCommandReport {
        self.orchestrate_claimed_space_invite(invite_id, authority_event_id)
    }
}
pub(crate) use facets_runtime_foundation::runtime_foundation::background_delivery_contracts::ClaimedInviteProcessingCandidate;

fn save_invite_admission_settlement(
    store: &mut dyn crate::LocalRuntimeStore,
    invite_id: &str,
    attempt: facets_sync::AttemptReport,
    seat_wait: Option<&str>,
    relay_retry_after_ms: Option<u64>,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    let attempt_count = store
        .load_invite_admission_attempt_count(invite_id)?
        .unwrap_or_default();
    match facets_sync::settle_attempt_after_relay_delay(
        attempt,
        attempt_count,
        now_unix_ms,
        relay_retry_after_ms,
    ) {
        None
        | Some(facets_sync::RowSettlement {
            verdict: facets_sync::RowVerdict::Refuse(_) | facets_sync::RowVerdict::ReasonGone(_),
            ..
        }) => store.settle_invite_admission(invite_id),
        Some(settlement) => {
            let wait_kind = match (settlement.next_attempt_unix_ms, settlement.verdict) {
                (None, facets_sync::RowVerdict::Wait(wait)) => Some(wait.kind_label()),
                _ => None,
            };
            store.defer_invite_admission(
                invite_id,
                settlement.next_attempt_unix_ms,
                wait_kind,
                wait_kind.and(seat_wait),
            )
        }
    }
}

fn invite_admission_seat_wait(report: &RuntimeCommandReport) -> Option<&'static str> {
    let reason = report.reason?.as_str();
    InviteAdmissionRefusal::stored_space_plan_admission_block(reason).map(|block| block.as_str())
}

fn invite_admission_attempt_report(report: &RuntimeCommandReport) -> facets_sync::AttemptReport {
    if report.status != crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable
    {
        return facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation);
    }
    refused_admission_attempt_report(report.reason)
}

pub(crate) fn refused_admission_verdict(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> Option<facets_sync::RowVerdict> {
    facets_sync::settle_attempt(refused_admission_attempt_report(Some(reason)), 0, 0)
        .map(|settlement| settlement.verdict)
}

fn refused_admission_attempt_report(
    reason: Option<crate::RuntimeDiagnosticErrorClass>,
) -> facets_sync::AttemptReport {
    use crate::RuntimeDiagnosticErrorClass as Class;
    use facets_sync::{
        AttemptReport, DataWait, GoneReason, ProcessWait, RefusalReason, RetryReason, Wait,
    };
    if reason.is_some_and(|reason| {
        InviteAdmissionRefusal::stored_space_plan_admission_block(reason.as_str()).is_some()
    }) {
        return AttemptReport::Waiting(Wait::Data(DataWait::PersonMustAct));
    }
    match reason {
        Some(
            Class::OWNER_AUTHORITY_REQUIRED
            | Class::DEVICE_ADMISSION_DENIED
            | Class::RELAY_SETTLEMENT_DENIED,
        ) => AttemptReport::NotAllowed(RefusalReason::PublishDenied),
        Some(Class::INVITE_INVALID) => AttemptReport::NotAllowed(RefusalReason::InvalidBody),
        Some(Class::INVITE_REQUIRED) => AttemptReport::ReasonGone(GoneReason::InviteNoLongerOwed),
        Some(Class::ADMISSION_CATCH_UP_PENDING) => {
            AttemptReport::Waiting(Wait::Process(ProcessWait::ReadUpToPosition))
        }
        Some(Class::JOIN_CONTENT_SEND_PENDING) => {
            AttemptReport::Waiting(Wait::Process(ProcessWait::OwnMembershipChangeUnfinished))
        }
        Some(Class::RELAY_UNAVAILABLE | Class::CLOUD_SESSION_UNAVAILABLE) => {
            AttemptReport::RelayUnreachable
        }
        Some(Class::STORE_UNAVAILABLE) => {
            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure)
        }
        reason => match reason.and_then(relay_class_for_diagnostic_class) {
            Some(class) if ADMISSION_BILLING_REFUSALS.contains(&class) => {
                AttemptReport::Waiting(Wait::Data(DataWait::PersonMustAct))
            }
            Some(class) => match facets_sync::relay_error_class_failure(class) {
                facets_sync::RelayFailureClass::Refused(_)
                    if !matches!(
                        class,
                        facets_sync::RelayErrorClass::ScopeDenied
                            | facets_sync::RelayErrorClass::ScopeClosed
                    ) =>
                {
                    AttemptReport::NotAllowed(RefusalReason::PublishDenied)
                }
                failure => facets_sync::attempt_report_for_relay_failure(&failure),
            },
            None => AttemptReport::NotPrepared(RetryReason::LocalPreparation),
        },
    }
}

const ADMISSION_BILLING_REFUSALS: [facets_sync::RelayErrorClass; 9] = [
    facets_sync::RelayErrorClass::EntitlementDenied,
    facets_sync::RelayErrorClass::SeatOverage,
    facets_sync::RelayErrorClass::StorageOverage,
    facets_sync::RelayErrorClass::SubscriptionLapsed,
    facets_sync::RelayErrorClass::EntitlementExpired,
    facets_sync::RelayErrorClass::EntitlementUnavailable,
    facets_sync::RelayErrorClass::EntitlementPending,
    facets_sync::RelayErrorClass::MemberLimitExceeded,
    facets_sync::RelayErrorClass::LimitRejected,
];

fn relay_class_for_diagnostic_class(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> Option<facets_sync::RelayErrorClass> {
    facets_sync::RelayErrorClass::ALL
        .into_iter()
        .find(|class| crate::diagnostics::runtime_relay_response_diagnostic_class(*class) == reason)
}

pub fn account_check_retries(reason: Option<crate::RuntimeDiagnosticErrorClass>) -> bool {
    use facets_sync::{AttemptReport, RowVerdict, Wake};
    let attempt = match reason {
        None => return false,
        Some(crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE) => return false,
        Some(_) if claimed_invite_processing_wake(reason) == Wake::LocalChange => return false,
        Some(
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED
            | crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
        ) => AttemptReport::NotAllowed(facets_sync::RefusalReason::InvalidBody),
        Some(reason) => relay_class_for_diagnostic_class(reason).map_or(
            AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation),
            |class| {
                facets_sync::attempt_report_for_relay_failure(
                    &facets_sync::relay_error_class_failure(class),
                )
            },
        ),
    };
    facets_sync::settle_attempt(attempt, 0, 0).is_some_and(|settlement| match settlement.verdict {
        RowVerdict::Retry(_) => true,
        RowVerdict::Wait(wait) => wait.wake() == Wake::Retry,
        RowVerdict::Refuse(_) | RowVerdict::ReasonGone(_) => false,
    })
}

fn claimed_invite_processing_wake(
    reason: Option<crate::RuntimeDiagnosticErrorClass>,
) -> facets_sync::Wake {
    match reason {
        Some(
            crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            | crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED
            | crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
            | crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED
            | crate::RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED,
        ) => facets_sync::Wake::LocalChange,
        _ => facets_sync::Wake::Retry,
    }
}

fn expected_claimed_invite_processing_unavailable(
    reason: Option<crate::RuntimeDiagnosticErrorClass>,
) -> bool {
    matches!(
        reason,
        Some(
            crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
                | crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED
                | crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
                | crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED
                | crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE
                | crate::RuntimeDiagnosticErrorClass::RELAY_SCOPE_BOOTSTRAP_PENDING
                | crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_UNAVAILABLE
                | crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR
                | crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY
                | crate::RuntimeDiagnosticErrorClass::SYNC_SERVICE_UNAVAILABLE
                | crate::RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED
        )
    )
}
