use super::{
    delivered_invite_claim_lifecycle_state, email_claim_handle_for_address,
    map_claim_invite_failure, parse_cross_account_claim_package,
    parse_delivered_invite_envelope_package, space_role_wire_value,
    unverified_identity_from_openmls_key_package,
    validate_delivered_claim_device_live_state_within_security_engine,
    validate_invite_envelope_claim_lifecycle, validate_openmls_key_package_facets_credential_chain,
    verify_cross_account_claim_package_signature, verify_signed_invite_envelope,
    FacetsMlsCredentialChainValidationContext, InviteClaimRequest, InviteState, NewTrustPin,
    SignedInviteEnvelopeValidationContext, TrustPinProvenance, TrustPinSource,
    TrustPinWriteOutcome,
};
use super::{
    ClaimedInvitePostCommitEvidence, JoinBootstrapMarkerInput, PreparedClaimedInviteAdmission,
    PreparedDeliveredInviteMaterialization, PreparedMemberReturnAdmission, SecurityEngine,
    SecurityFailure, StoredSyncKeyingEpoch,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::LocalStoreHandle;
use crate::{
    DeliveredClaimPackageGauntletStep, ProcessDeliveredClaimPackageReport,
    ProcessDeliveredClaimPackageRequest,
};
use facets_store::{InviteClaimResult, StoreError};
use facets_sync::SpaceId;

pub fn align_local_account_authority_to_pinned_generation(
    store: &mut dyn crate::LocalRuntimeStore,
    account_subject: &str,
    account_binding_public_key: Vec<u8>,
    pinned_authority_generation: u64,
) -> Result<(), SecurityFailure> {
    store
        .align_account_authority_to_pinned_generation(
            account_subject,
            account_binding_public_key,
            pinned_authority_generation,
        )
        .map_err(|error| {
            let class = crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error);
            SecurityFailure::with_deferred_diagnostic(
                account_authority_write_failure_reason(error),
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                    class,
                    false,
                ),
            )
        })
}

fn account_authority_write_failure_reason(error: StoreError) -> crate::SecurityFailureCode {
    if matches!(
        error,
        StoreError::StoreUnavailable { .. }
            | StoreError::Sqlite(..)
            | StoreError::Validation(_)
            | StoreError::Serialization(_)
            | StoreError::Filesystem { .. }
            | StoreError::TimeFormat
            | StoreError::InvariantViolation(_)
    ) {
        crate::SecurityFailureCode::StoreUnavailable
    } else {
        crate::SecurityFailureCode::InviteInvalid
    }
}

pub(super) struct InviteAdmissionCeremony<'a> {
    pub(super) security: &'a SecurityEngine,
    pub(super) store: &'a LocalStoreHandle,
}

impl<'a> InviteAdmissionCeremony<'a> {
    fn new(security: &'a SecurityEngine, store: &'a LocalStoreHandle) -> Self {
        Self { security, store }
    }
}

impl SecurityEngine {
    pub fn invite_processing_authority_event_id(
        &self,
        local_root: &facets_crypto::LocalRootSecret,
        invite_id: &str,
    ) -> Option<String> {
        facets_crypto::invited_member_processing_event_id(
            facets_crypto::space_member_registration_token(local_root, invite_id).as_ref(),
        )
    }

    pub fn parse_delivered_invite_package_for_recipient(
        &self,
        package_bytes: &[u8],
    ) -> Result<super::DeliveredInviteEnvelopePackage, SecurityFailure> {
        super::parse_delivered_invite_package(package_bytes)
            .map_err(|failure| self.record_deferred_security_failure(failure))
    }

    pub fn delivered_package_matches_invite_id(
        &self,
        package: &super::DeliveredInviteEnvelopePackage,
        invite_id: &str,
    ) -> bool {
        super::delivered_package_matches_invite_id(package, invite_id)
    }

    pub fn delivered_package_matches_claim_secret(
        &self,
        package: &super::DeliveredInviteEnvelopePackage,
        claim_secret_preimage: &[u8],
    ) -> bool {
        super::delivered_package_matches_claim_secret(package, claim_secret_preimage)
    }

    pub fn claimed_invite_matches_recipient_binding(
        &self,
        invite: &super::StoredInviteAuthorityRecord,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> bool {
        super::claimed_invite_matches_recipient_binding(
            invite,
            account_subject,
            device_id,
            device_binding_id,
        )
    }

    pub fn delivered_material_matches_request(
        &self,
        stored_package_bytes: &[u8],
        request_package_bytes: &[u8],
    ) -> bool {
        super::delivered_material_matches_request(stored_package_bytes, request_package_bytes)
    }

    pub fn openmls_key_package_content_identity_for_acceptance(
        &self,
        key_package_bytes: &[u8],
    ) -> Result<String, SecurityFailure> {
        super::openmls_key_package_content_identity_for_acceptance(key_package_bytes)
    }

    pub fn durable_acceptance_intent_matches(
        &self,
        package_bytes: &[u8],
        invite: &super::StoredInviteAuthorityRecord,
        key_package_state: &facets_store::StoredOpenMlsKeyPackageState,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> Result<bool, SecurityFailure> {
        super::durable_acceptance_intent_matches(
            package_bytes,
            invite,
            key_package_state,
            account_subject,
            device_id,
            device_binding_id,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))
    }

    pub fn pending_invite_matches_recipient_account(
        &self,
        invite: &super::StoredInviteAuthorityRecord,
        account_subject: &str,
    ) -> bool {
        super::pending_invite_matches_recipient_account(invite, account_subject)
    }

    pub fn verified_claimant_matches_account(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        account_subject: &str,
    ) -> bool {
        super::verified_claimant_matches_account(assertion, account_subject)
    }

    pub fn verified_claimant_matches_invite_claim(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        invite: &super::StoredInviteAuthorityRecord,
    ) -> bool {
        super::verified_claimant_matches_invite_claim(assertion, invite)
    }

    pub fn verified_claimant_matches_authority_generation(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        authority_generation: u64,
    ) -> bool {
        super::verified_claimant_matches_authority_generation(assertion, authority_generation)
    }

    pub fn verified_claimant_email_handle(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
    ) -> String {
        super::verified_claimant_email_handle(assertion)
    }

    pub fn validate_recipient_claim_lifecycle(
        &self,
        envelope: &facets_crypto::VerifiedSignedInviteEnvelope,
        lifecycle_state: facets_crypto::InviteEnvelopeLifecycleState,
        claim_secret_preimage: &[u8],
        now_unix_ms: u64,
    ) -> Result<(), SecurityFailure> {
        super::validate_recipient_claim_lifecycle(
            envelope,
            lifecycle_state,
            claim_secret_preimage,
            now_unix_ms,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))
    }

    pub fn generate_invite_key_package_material(
        &self,
        participant_id: &str,
        mls_leaf_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
        reuse: facets_crypto::KeyPackageReuse,
    ) -> Result<facets_crypto::OpenMlsKeyPackageMaterial, SecurityFailure> {
        super::generate_invite_key_package_material(
            participant_id,
            mls_leaf_signer,
            device_identity_certificate_bytes,
            mls_leaf_certificate_bytes,
            reuse,
        )
    }

    pub fn issue_recipient_claim_package(
        &self,
        device_identity_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        envelope_id: String,
        claim_secret_preimage: Vec<u8>,
        claimant_identity_assertion_bytes: Vec<u8>,
        claimant_key_package_bytes: Vec<u8>,
        claimant_authority_generation: u64,
        claimant_profile_key_capsule: Vec<u8>,
    ) -> Result<Vec<u8>, SecurityFailure> {
        super::issue_recipient_claim_package(
            device_identity_signer,
            envelope_id,
            claim_secret_preimage,
            claimant_identity_assertion_bytes,
            claimant_key_package_bytes,
            claimant_authority_generation,
            claimant_profile_key_capsule,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))
    }

    pub fn delivered_claim_package_request_is_complete(
        &self,
        request: &ProcessDeliveredClaimPackageRequest,
    ) -> bool {
        super::claim_packages::delivered_claim_package_request_is_complete(request)
    }

    pub fn validate_invite_claim_runtime_binding(
        &self,
        context_account_subject: &str,
        context_device_binding_id: &str,
        binding: &RuntimeAccountBinding,
        request: &super::InviteClaimRequest,
    ) -> Result<(), SecurityFailure> {
        super::validate_invite_claim_runtime_binding(
            context_account_subject,
            context_device_binding_id,
            binding,
            request,
        )
    }

    pub fn delivered_invite_claim_lifecycle_state(
        &self,
        state: super::InviteEnvelopeLifecycleState,
    ) -> Result<super::InviteEnvelopeLifecycleState, SecurityFailure> {
        super::delivered_invite_claim_lifecycle_state(state)
    }

    pub fn map_recipient_acceptance_commit_failure(
        &self,
        error: super::InviteAdmissionError,
    ) -> SecurityFailure {
        self.record_runtime_local_failure(
            "invite-membership-admission",
            crate::RuntimeDiagnosticStage::CLAIMED_INVITE_ADMISSION,
            {
                if let Some(diagnostics) = self.diagnostics_recorder_handle() {
                    diagnostics.record_invite_error_causes(
                        crate::RuntimeDiagnosticStage::CLAIMED_INVITE_ADMISSION,
                        &error,
                    );
                }
                crate::diagnostics::invite_admission_error_class(&error)
            },
            false,
        );
        super::map_claim_invite_failure(error)
    }

    pub fn persist_openmls_key_package_state_for_current_device(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        device_id: &str,
        device_binding_id: &str,
        mls_leaf_signing_public_key: &[u8],
        key_package_bytes: &[u8],
        provider_state_bytes: &[u8],
    ) -> Result<(), SecurityFailure> {
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        super::persist_openmls_key_package_state_for_current_device(
            store.as_mut(),
            binding,
            device_id,
            device_binding_id,
            mls_leaf_signing_public_key,
            key_package_bytes,
            provider_state_bytes,
        )
    }

    pub fn build_delivered_invite_envelope_package_bytes(
        &self,
        store: &LocalStoreHandle,
        invite: &super::NewInviteAuthorityRecord,
        claim_secret_preimage: &[u8],
        member_registration_token: &[u8],
        space_display_name: &str,
        inviter_display_name: Option<&str>,
        inviter_wake_address: String,
    ) -> Result<Vec<u8>, SecurityFailure> {
        let stored_invite = super::stored_invite_from_new_within_security_engine(invite);
        InviteAdmissionCeremony::new(self, store).build_delivered_invite_envelope_package_bytes(
            &stored_invite,
            claim_secret_preimage,
            member_registration_token,
            space_display_name,
            inviter_display_name,
            inviter_wake_address,
        )
    }

    pub fn prepare_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<Option<PreparedDeliveredInviteMaterialization>, SecurityFailure> {
        InviteAdmissionCeremony::new(self, store).prepare_delivered_invite_materialization(
            binding,
            invite_id,
            delivered_envelope_package_bytes,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
        )
    }

    pub fn complete_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        prepared: PreparedDeliveredInviteMaterialization,
        inviter_assertion_bytes: &[u8],
    ) -> Result<bool, SecurityFailure> {
        InviteAdmissionCeremony::new(self, store)
            .complete_delivered_invite_materialization(prepared, inviter_assertion_bytes)
    }

    pub fn prepare_claimed_invite_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        invite_id: &str,
    ) -> Result<Option<PreparedClaimedInviteAdmission>, SecurityFailure> {
        InviteAdmissionCeremony::new(self, store).prepare_claimed_invite_admission(
            binding,
            current_device_binding_id,
            invite_id,
        )
    }

    pub fn prepare_member_return_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<PreparedMemberReturnAdmission, SecurityFailure> {
        InviteAdmissionCeremony::new(self, store).prepare_member_return_admission(
            binding,
            current_device_binding_id,
            request_id,
            now_unix_ms,
        )
    }

    pub fn complete_claimed_invite_post_reconciliation(
        &self,
        store: &LocalStoreHandle,
        evidence: ClaimedInvitePostCommitEvidence,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure> {
        InviteAdmissionCeremony::new(self, store)
            .complete_claimed_invite_post_reconciliation(evidence, persisted_epoch)
    }

    pub fn finalize_relay_settled_claimed_invite(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
        authority_frontier_id: &str,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure> {
        let invite = store
            .main_store_handle_lock()
            .map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?
            .load_invite_authority_record(invite_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_ENVELOPE_RECORD_LOAD,
                    {
                        if let Some(diagnostics) = self.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteRequired))?;
        let evidence = ClaimedInvitePostCommitEvidence::for_staged_candidate(
            invite,
            authority_frontier_id.to_string(),
        );
        InviteAdmissionCeremony::new(self, store)
            .complete_claimed_invite_post_reconciliation(evidence, persisted_epoch)
    }

    pub fn claimed_invite_join_bootstrap_repair_input(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<Option<JoinBootstrapMarkerInput>, SecurityFailure> {
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        let invite = store
            .load_invite_authority_record(invite_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_CLAIM_RECORD_LOAD,
                    {
                        if let Some(diagnostics) = self.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteRequired))?;
        if invite
            .expected_joiner_bootstrap_control_event_id
            .as_deref()
            .is_some()
        {
            return Ok(None);
        }
        let processed = super::load_processed_invite_claim_result(store.as_mut(), &invite)
            .map_err(processed_invite_claim_failure)?
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SyncAuthorityRequired)
            })?;
        let authority_frontier_id = processed
            .provenance
            .and_then(|provenance| provenance.authority_frontier_id)
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SyncAuthorityRequired)
            })?;
        Ok(Some(JoinBootstrapMarkerInput::for_repair(
            invite.invite_id,
            authority_frontier_id,
        )))
    }

    pub fn processed_claimed_invite_result(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<InviteClaimResult, SecurityFailure> {
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        let invite = store
            .load_invite_authority_record(invite_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_RESULT_RECORD_LOAD,
                    {
                        if let Some(diagnostics) = self.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteRequired))?;
        super::load_processed_invite_claim_result(store.as_mut(), &invite)
            .map_err(processed_invite_claim_failure)?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::SyncAuthorityRequired))
    }
}

fn processed_invite_claim_failure(error: StoreError) -> SecurityFailure {
    match error {
        StoreError::InvalidAuthorityState { .. } => {
            SecurityFailure::new(crate::SecurityFailureCode::InvalidSyncAuthority)
        }
        _ => SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable),
    }
}

use super::{
    map_delivered_invite_trust_pin_failure, map_invite_admission_failure,
    DeliveredInviteEnvelopePackage, InviteEnvelopeLifecycleState, NewInviteAuthorityRecord,
    NewInviteRelayPackageUpload, StoredInviteAuthorityRecord, VerifiedIdentityAssertion,
    VerifiedSignedInviteEnvelope,
};

impl SecurityEngine {
    pub fn issue_space_invite(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        record: NewInviteAuthorityRecord,
        relay_package_upload: Option<NewInviteRelayPackageUpload>,
        relay_package_upload_status: facets_store::InviteRelayPackageUploadStatus,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, SecurityFailure> {
        let context = self.current_context()?;
        if context.account_subject != binding.account_id
            || record.actor_binding.account_subject != binding.account_id
            || context.device_binding_id != record.actor_binding.device_binding_id
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ));
        }
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        match relay_package_upload {
            Some(upload) => store
                .save_invite_authority_record_with_relay_package_upload(
                    record,
                    upload,
                    relay_package_upload_status,
                    now_unix_ms,
                )
                .map(|(invite, _)| invite)
                .map_err(map_invite_admission_failure),
            None => store
                .authorize_invite_authority_record(record)
                .map_err(map_invite_admission_failure),
        }
    }

    pub fn verify_countersigned_identity_assertion_for_runtime(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedIdentityAssertion, SecurityFailure> {
        if assertion_bytes.is_empty() {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::IdentityAssertionRequired,
            ));
        }
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                self.record_runtime_local_failure(
                    diagnostic_operation,
                    diagnostic_stage,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    true,
                );
                SecurityFailure::after_diagnostic(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        let verification =
            self.host
                .verify_archived_identity_assertion(&mut **store, assertion_bytes, None);
        drop(store);
        verification.map_err(|error| {
            let (error_class, retryable) =
                self.host.identity_assertion_verification_diagnostic(&error);
            self.record_runtime_local_failure(
                diagnostic_operation,
                diagnostic_stage,
                error_class,
                retryable,
            );
            SecurityFailure::after_diagnostic(crate::SecurityFailureCode::IdentityAssertionInvalid)
        })
    }

    pub fn verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
    ) -> Result<
        VerifiedIdentityAssertion,
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
    >{
        let mut store = store.main_store_handle_lock().map_err(|error| { self.record_runtime_operation_error(error.diagnostic()); {
            facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Store(
                StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None },
            )
        } })?;
        self.host
            .verify_archived_identity_assertion(&mut **store, assertion_bytes, None)
    }

    pub fn verify_delivered_invite_envelope_package_for_acceptance(
        &self,
        store: &LocalStoreHandle,
        invitee_account_subject: &str,
        invite: &StoredInviteAuthorityRecord,
        package: &DeliveredInviteEnvelopePackage,
        inviter_assertion_bytes: &[u8],
        now_unix_ms: u64,
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedSignedInviteEnvelope, SecurityFailure> {
        let pin_entry_id = format!(
            "delivered-envelope-pin-{}-{}",
            invite.invite_id, invite.authority_event_id
        );
        self.verify_delivered_invite_envelope_package_for_acceptance_with_pin_entry_id(
            store,
            invitee_account_subject,
            invite,
            package,
            inviter_assertion_bytes,
            now_unix_ms,
            pin_entry_id,
            diagnostic_operation,
            diagnostic_stage,
        )
    }

    pub(crate) fn verify_delivered_invite_envelope_package_for_acceptance_with_pin_entry_id(
        &self,
        store: &LocalStoreHandle,
        invitee_account_subject: &str,
        invite: &StoredInviteAuthorityRecord,
        package: &DeliveredInviteEnvelopePackage,
        inviter_assertion_bytes: &[u8],
        now_unix_ms: u64,
        pin_entry_id: String,
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedSignedInviteEnvelope, SecurityFailure> {
        if package.envelope_id != invite.invite_id
            || package.expires_at_unix_ms != invite.expires_at_unix_ms
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        let Some(claim_handle) = invite.intended_recipient_binding.claim_handle.as_deref() else {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        };
        if package.recipient_claim_handle != claim_handle {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        let envelope_lifecycle_state =
            delivered_invite_claim_lifecycle_state(package.lifecycle_state)?;

        let verified_assertion = self.verify_countersigned_identity_assertion_for_runtime(
            store,
            inviter_assertion_bytes,
            diagnostic_operation,
            diagnostic_stage,
        )?;
        if verified_assertion.facets_account_id != invite.inviter_binding.account_subject {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::IdentityAssertionInvalid,
            ));
        }
        let verified_envelope = verify_signed_invite_envelope(
            &package.signed_invite_envelope_bytes,
            &SignedInviteEnvelopeValidationContext {
                pinned_account_binding_public_key: verified_assertion
                    .account_binding_public_key
                    .clone(),
                current_authority_generation: verified_assertion.authority_generation,
                now_unix_ms,
            },
        )
        .map_err(|error| {
            self.record_runtime_local_failure(
                diagnostic_operation,
                diagnostic_stage,
                crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                false,
            );
            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        })?;
        if verified_envelope.envelope_id != invite.invite_id
            || verified_envelope.space_id != invite.space_id
            || verified_envelope.role != space_role_wire_value(invite.role)
            || verified_envelope.accepted_epoch != invite.accepted_epoch
            || verified_envelope.authority_event_id != invite.authority_event_id
            || verified_envelope.recipient_claim_handle != claim_handle
            || verified_envelope.expires_at_unix_ms != invite.expires_at_unix_ms
            || verified_envelope.inviter_account_id != invite.inviter_binding.account_subject
            || verified_envelope.inviter_participant_id != invite.inviter_binding.participant_id
            || verified_envelope.inviter_device_id != invite.inviter_binding.device_id
            || verified_envelope.inviter_device_binding_id
                != invite.inviter_binding.device_binding_id
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        match envelope_lifecycle_state {
            InviteEnvelopeLifecycleState::Pending => {}
            InviteEnvelopeLifecycleState::Consumed | InviteEnvelopeLifecycleState::Revoked => {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::InviteInvalid,
                ));
            }
        }
        let pin = NewTrustPin {
            entry_id: pin_entry_id,
            owner_account_subject: invitee_account_subject.to_string(),
            subject_account_id: invite.inviter_binding.account_subject.clone(),
            subject_clerk_subject_id: verified_assertion.clerk_subject_id,
            account_binding_public_key: verified_assertion.account_binding_public_key,
            authority_generation: verified_assertion.authority_generation,
            trust_source: TrustPinSource::ProviderAsserted,
            provenance: TrustPinProvenance {
                timestamp_unix_ms: now_unix_ms,
                originating_flow: "delivered-invite-envelope-inviter-assertion".to_string(),
                evidence_artifact: inviter_assertion_bytes.to_vec(),
            },
        };
        {
            let mut store = store.main_store_handle_lock().map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::TrustPinStoreUnavailable)
                }
            })?;
            let pin_result = store.introduce_or_confirm_trust_pin(pin);
            if let Err(error) = &pin_result {
                self.record_runtime_store_error(
                    crate::RuntimeStoreErrorDiagnostic::from_trust_pin_error(
                        "delivered-invite-trust-pin-write",
                        invite.invite_id.clone(),
                        invite.space_id.clone(),
                        error,
                    ),
                );
            }
            match pin_result.map_err(map_delivered_invite_trust_pin_failure)? {
                TrustPinWriteOutcome::Introduced(_)
                | TrustPinWriteOutcome::Confirmed(_)
                | TrustPinWriteOutcome::RecoveryObserved(_) => {}
                TrustPinWriteOutcome::ConflictQuarantined { .. } => {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::TrustPinQuarantined,
                    ));
                }
            }
        }
        Ok(verified_envelope)
    }
}

impl InviteAdmissionCeremony<'_> {
    pub(crate) fn process_delivered_claim_package_validated(
        &self,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
        binding: &RuntimeAccountBinding,
        request: ProcessDeliveredClaimPackageRequest,
        claimant_profile_key: Vec<u8>,
        mut completed_steps: Vec<crate::DeliveredClaimPackageGauntletStep>,
    ) -> ProcessDeliveredClaimPackageReport {
        let delivered_package = match parse_delivered_invite_envelope_package(
            &request.delivered_envelope_package_bytes,
        ) {
            Ok(package) => package,
            Err(error) => {
                self.security.record_runtime_local_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                    crate::diagnostics::runtime_delivered_invite_material_error_class(&error),
                    false,
                );
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
        };
        let Some(claimant_space_participant_id) = facets_crypto::invited_space_participant_id(
            &delivered_package.member_registration_token,
        ) else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        };
        let claim_package = match parse_cross_account_claim_package(&request.claim_package_bytes) {
            Ok(package) => package,
            Err(error) => {
                self.security.record_runtime_local_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_FETCH,
                    crate::diagnostics::runtime_cross_account_claim_package_error_class(&error),
                    false,
                );
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
        };
        if delivered_package.envelope_id != request.invite_id
            || claim_package.envelope_id != request.invite_id
        {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        }
        let now_unix_ms = match facets_clock_entropy::positive_unix_time_ms() {
            Some(now) => now,
            None => {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                    completed_steps,
                );
            }
        };

        let (claim_route_invite, pre_admitted_seat, verified_envelope) = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            let invite = match store.load_invite_authority_record(&request.invite_id) {
                Ok(Some(invite))
                    if matches!(
                        invite.invite_state,
                        InviteState::Pending | InviteState::PreAdmitted
                    ) =>
                {
                    Some(invite)
                }
                Ok(Some(_)) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                        completed_steps,
                    );
                }
                Ok(None) => None,
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_INVITE_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                                    &diagnostic_error,
                                );
                            }
                            diagnostic_error.diagnostic_class()
                        },
                        diagnostic_error.diagnostic_retryable(),
                    );

                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            if invite.as_ref().is_some_and(|invite| {
                invite.inviter_binding.account_subject != binding.account_id
                    || delivered_package.expires_at_unix_ms != invite.expires_at_unix_ms
                    || delivered_package.recipient_claim_handle
                        != invite
                            .intended_recipient_binding
                            .claim_handle
                            .clone()
                            .unwrap_or_default()
            }) {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            let inviter_binding_public_key = match store
                .load_account_authority_binding_public_key(&binding.account_id)
            {
                Ok(Some(public_key)) => public_key,
                Ok(None) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        completed_steps,
                    );
                }
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_ACCOUNT_KEY_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE, &diagnostic_error); } diagnostic_error.diagnostic_class() }, diagnostic_error.diagnostic_retryable());

                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            let inviter_generation = match store
                .load_account_authority_generation(&binding.account_id)
            {
                Ok(generation) if generation > 0 => generation,
                Ok(_) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        completed_steps,
                    );
                }
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_ACCOUNT_GENERATION_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE, &diagnostic_error); } diagnostic_error.diagnostic_class() }, diagnostic_error.diagnostic_retryable());

                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            let verified_envelope = match verify_signed_invite_envelope(
                &delivered_package.signed_invite_envelope_bytes,
                &SignedInviteEnvelopeValidationContext {
                    pinned_account_binding_public_key: inviter_binding_public_key,
                    current_authority_generation: inviter_generation,
                    now_unix_ms: request.claimed_at_unix_ms,
                },
            ) {
                Ok(verified) => verified,
                Err(error) => {
                    self.security.record_runtime_local_failure(
                        "invite-membership-admission",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                        crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                        false,
                    );
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        completed_steps,
                    );
                }
            };
            if verified_envelope.envelope_id != request.invite_id
                || verified_envelope.recipient_claim_handle
                    != delivered_package.recipient_claim_handle
                || verified_envelope.expires_at_unix_ms != delivered_package.expires_at_unix_ms
                || verified_envelope.inviter_account_id != binding.account_id
                || invite.as_ref().is_some_and(|invite| {
                    verified_envelope.space_id != invite.space_id
                        || verified_envelope.role != space_role_wire_value(invite.role)
                        || verified_envelope.accepted_epoch != invite.accepted_epoch
                        || (invite.invite_state == InviteState::Pending
                            && verified_envelope.authority_event_id != invite.authority_event_id)
                        || verified_envelope.inviter_participant_id
                            != invite.inviter_binding.participant_id
                        || verified_envelope.inviter_device_id != invite.inviter_binding.device_id
                        || verified_envelope.inviter_device_binding_id
                            != invite.inviter_binding.device_binding_id
                })
            {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            let pre_admitted_seat = match store.load_space_member_authority_record(
                &SpaceId::from(verified_envelope.space_id.as_str()),
                &claimant_space_participant_id,
            ) {
                Ok(seat) => seat.filter(|seat| seat.awaits_acceptance()),
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_SEAT_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                                    &diagnostic_error,
                                );
                            }
                            diagnostic_error.diagnostic_class()
                        },
                        diagnostic_error.diagnostic_retryable(),
                    );
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            let claim_route_invite = match (&pre_admitted_seat, invite) {
                (Some(_), _) => None,
                (None, Some(invite)) if invite.invite_state == InviteState::Pending => Some(invite),
                (None, _) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
                        completed_steps,
                    );
                }
            };
            (claim_route_invite, pre_admitted_seat, verified_envelope)
        };
        let space_id = SpaceId::from(verified_envelope.space_id.as_str());
        completed_steps.push(DeliveredClaimPackageGauntletStep::EnvelopeLookupAndLifecycle);

        let envelope_lifecycle_state =
            match delivered_invite_claim_lifecycle_state(delivered_package.lifecycle_state) {
                Ok(state) => state,
                Err(error) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        error.security_failure_diagnostic_class(),
                        completed_steps,
                    );
                }
            };
        if let Err(error) = validate_invite_envelope_claim_lifecycle(
            &verified_envelope,
            envelope_lifecycle_state,
            &claim_package.claim_secret_preimage,
            request.claimed_at_unix_ms,
        ) {
            self.security.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::CLAIM_LIFECYCLE,
                crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                false,
            );
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        }
        completed_steps.push(DeliveredClaimPackageGauntletStep::ClaimSecretCommitment);

        let (verified_claimant_assertion, pin) = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            let verified_assertion = match self.security.host.verify_archived_identity_assertion(
                store.as_mut(),
                &claim_package.claimant_identity_assertion_bytes,
                None,
            ) {
                Ok(verified) => verified,
                Err(error) => {
                    let diagnostic = self
                        .security
                        .host
                        .identity_assertion_verification_diagnostic(&error);
                    drop(store);
                    self.security.record_runtime_local_failure(
                        "invite-claim-processing",
                        crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
                        diagnostic.0,
                        diagnostic.1,
                    );
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        completed_steps,
                    );
                }
            };
            let intended_account = match (&claim_route_invite, &pre_admitted_seat) {
                (Some(invite), _) => invite.intended_recipient_binding.account_subject.as_deref(),
                (None, Some(seat)) => Some(seat.account_subject.as_str()),
                (None, None) => None,
            };
            if intended_account.is_some_and(|account_subject| {
                account_subject != verified_assertion.facets_account_id
            }) {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            let verified_email_claim_handle =
                email_claim_handle_for_address(&verified_assertion.verified_email);
            if !delivered_package.recipient_claim_handle.is_empty()
                && delivered_package.recipient_claim_handle != verified_email_claim_handle
            {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            if verified_assertion.authority_generation
                != claim_package.claimant_authority_generation
            {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            match store.ensure_trust_dependent_operations_allowed(
                &binding.account_id,
                &verified_assertion.facets_account_id,
            ) {
                Ok(()) => {}
                Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::TRUST_PIN_QUARANTINED,
                        completed_steps,
                    );
                }
                Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(_)) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            }
            let provider_asserted_pin = NewTrustPin {
                entry_id: format!(
                    "relay-claim-pin-{}-{}",
                    request.invite_id, request.claim_authority_event_id
                ),
                owner_account_subject: binding.account_id.clone(),
                subject_account_id: verified_assertion.facets_account_id.clone(),
                subject_clerk_subject_id: verified_assertion.clerk_subject_id.clone(),
                account_binding_public_key: verified_assertion.account_binding_public_key.clone(),
                authority_generation: verified_assertion.authority_generation,
                trust_source: TrustPinSource::ProviderAsserted,
                provenance: TrustPinProvenance {
                    timestamp_unix_ms: now_unix_ms,
                    originating_flow: "relay-delivered-cross-account-claim".to_string(),
                    evidence_artifact: claim_package.claimant_identity_assertion_bytes.clone(),
                },
            };
            let existing_active_pin = match store
                .load_active_trust_pin(&binding.account_id, &verified_assertion.facets_account_id)
            {
                Ok(pin) => pin,
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_PIN_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                                    &diagnostic_error,
                                );
                            }
                            diagnostic_error.diagnostic_class()
                        },
                        diagnostic_error.diagnostic_retryable(),
                    );

                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            if existing_active_pin.as_ref().is_some_and(|active_pin| {
                active_pin.last_accepted_authority_generation
                    > verified_assertion.authority_generation
            }) {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            if existing_active_pin.as_ref().is_some_and(|active_pin| {
                active_pin.last_accepted_authority_generation
                    == verified_assertion.authority_generation
                    && active_pin.account_binding_public_key
                        != verified_assertion.account_binding_public_key
            }) {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
            let pin = if let Some(active_pin) = existing_active_pin.filter(|active_pin| {
                active_pin.account_binding_public_key
                    == verified_assertion.account_binding_public_key
                    && active_pin.last_accepted_authority_generation
                        == verified_assertion.authority_generation
            }) {
                active_pin
            } else {
                match store
                    .introduce_or_confirm_trust_pin(provider_asserted_pin)
                    .map_err(|error| {
                        let (diagnostic_cause, diagnostic_retryable) =
                            crate::diagnostics::security_trust_pin_store_diagnostic(&error);
                        self.security.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                            crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_PIN_WRITE,
                            diagnostic_cause,
                            diagnostic_retryable,
                        );
                        SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                    }) {
                    Ok(TrustPinWriteOutcome::Introduced(entry))
                    | Ok(TrustPinWriteOutcome::Confirmed(entry))
                    | Ok(TrustPinWriteOutcome::RecoveryObserved(entry)) => entry,
                    Ok(TrustPinWriteOutcome::ConflictQuarantined { .. }) => {
                        return ProcessDeliveredClaimPackageReport::unavailable(
                            state,
                            crate::RuntimeDiagnosticErrorClass::TRUST_PIN_QUARANTINED,
                            completed_steps,
                        );
                    }
                    Err(error) => {
                        return ProcessDeliveredClaimPackageReport::unavailable(
                            state,
                            error.security_failure_diagnostic_class(),
                            completed_steps,
                        );
                    }
                }
            };
            (verified_assertion, pin)
        };
        completed_steps.push(DeliveredClaimPackageGauntletStep::ClaimantIdentityAssertion);

        let key_package_identity = match unverified_identity_from_openmls_key_package(
            &claim_package.claimant_key_package_bytes,
        ) {
            Ok(identity) => identity,
            Err(error) => {
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_KEY_IDENTITY,
                    crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                    false,
                );

                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
        };
        let Some(claimant_space_device_label) = facets_crypto::invited_space_device_label(
            &delivered_package.member_registration_token,
            &key_package_identity.device_binding_id,
        ) else {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        };
        if key_package_identity.account_id != verified_claimant_assertion.facets_account_id
            || key_package_identity.authority_generation
                != verified_claimant_assertion.authority_generation
            || key_package_identity.account_binding_public_key != pin.account_binding_public_key
            || pin.last_accepted_authority_generation
                != verified_claimant_assertion.authority_generation
        {
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        }
        let key_package_verification = match validate_openmls_key_package_facets_credential_chain(
            &claim_package.claimant_key_package_bytes,
            &FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: pin.account_binding_public_key.clone(),
                expected_account_id: verified_claimant_assertion.facets_account_id.clone(),
                expected_device_id: Some(key_package_identity.device_id.clone()),
                expected_device_binding_id: key_package_identity.device_binding_id.clone(),
                expected_participant_id: Some(key_package_identity.participant_id.clone()),
                expected_mls_leaf_signing_public_key: key_package_identity
                    .mls_leaf_signing_public_key
                    .clone(),
                current_authority_generation: pin.last_accepted_authority_generation,
            },
        ) {
            Ok(verified) => verified,
            Err(error) => {
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_KEY_CHAIN,
                    crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                    false,
                );

                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    completed_steps,
                );
            }
        };
        completed_steps.push(DeliveredClaimPackageGauntletStep::PinAnchoredKeyPackage);

        if let Err(error) = verify_cross_account_claim_package_signature(
            &claim_package,
            &key_package_verification
                .credential_chain
                .device_identity
                .device_identity_public_key,
        ) {
            self.security.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_FETCH,
                crate::diagnostics::runtime_cross_account_claim_package_error_class(&error),
                false,
            );
            return ProcessDeliveredClaimPackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                completed_steps,
            );
        }
        if let Some(invite) = &claim_route_invite {
            if let Err(error) = validate_delivered_claim_device_live_state_within_security_engine(
                self.security,
                self.store,
                binding,
                &key_package_identity,
                &claimant_space_participant_id,
                invite,
            ) {
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    error.security_failure_diagnostic_class(),
                    completed_steps,
                );
            }
            completed_steps.push(DeliveredClaimPackageGauntletStep::ClaimantDeviceLiveState);
        }

        let claim_result = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        completed_steps,
                    );
                }
            };
            if let Err(error) = align_local_account_authority_to_pinned_generation(
                store.as_mut(),
                &verified_claimant_assertion.facets_account_id,
                pin.account_binding_public_key.clone(),
                pin.last_accepted_authority_generation,
            ) {
                drop(store);
                let error = self.security.record_deferred_security_failure(error);
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    error.security_failure_diagnostic_class(),
                    completed_steps,
                );
            }
            let Some(_) = claim_route_invite else {
                return match store.settle_pre_admitted_space_member_acceptance(
                    &space_id,
                    &claimant_space_participant_id,
                    request.claimed_at_unix_ms,
                ) {
                    Ok(true) => ProcessDeliveredClaimPackageReport::applied(state, completed_steps),
                    Ok(false) => ProcessDeliveredClaimPackageReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::ADMISSION_CATCH_UP_PENDING,
                        completed_steps,
                    ),
                    Err(error) => {
                        let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                        self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_BOOTSTRAP_MARKER_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE, &diagnostic_error); } diagnostic_error.diagnostic_class() }, diagnostic_error.diagnostic_retryable());
                        ProcessDeliveredClaimPackageReport::unavailable(
                            state,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            completed_steps,
                        )
                    }
                };
            };
            store.claim_invite_authority(
                InviteClaimRequest {
                    sibling_devices: request.sibling_devices.clone(),
                    invite_id: request.invite_id.clone(),
                    claimant_account_subject: verified_claimant_assertion.facets_account_id.clone(),
                    claimant_participant_id: claimant_space_participant_id.clone(),
                    claimant_device_id: claimant_space_device_label.clone(),
                    claimant_device_binding_id: key_package_identity.device_binding_id.clone(),
                    claimant_device_signing_public_key: key_package_identity
                        .mls_leaf_signing_public_key
                        .clone(),
                    key_package_bytes: claim_package.claimant_key_package_bytes.clone(),
                    claimant_identity_assertion_bytes: claim_package
                        .claimant_identity_assertion_bytes
                        .clone(),
                    claimant_profile_key: claimant_profile_key.clone(),
                    claimant_verified_email_claim_handles: vec![email_claim_handle_for_address(
                        &verified_claimant_assertion.verified_email,
                    )],
                    authority_event_id: request.claim_authority_event_id.clone(),
                },
                facets_store::InviteClaimTarget::Claimed,
            )
        };
        match claim_result {
            Ok(_) => {}
            Err(error) => {
                self.security.record_runtime_local_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_ADMISSION,
                    {
                        if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                            diagnostics.record_invite_error_causes(
                                crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                                &error,
                            );
                        }
                        crate::diagnostics::invite_admission_error_class(&error)
                    },
                    false,
                );
                return ProcessDeliveredClaimPackageReport::unavailable(
                    state,
                    map_claim_invite_failure(error).security_failure_diagnostic_class(),
                    completed_steps,
                );
            }
        }
        ProcessDeliveredClaimPackageReport::applied(state, completed_steps)
    }
}

impl SecurityEngine {
    pub fn process_delivered_claim_package_validated(
        &self,
        store: &LocalStoreHandle,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
        binding: &RuntimeAccountBinding,
        request: ProcessDeliveredClaimPackageRequest,
        claimant_profile_key: Vec<u8>,
        completed_steps: Vec<crate::DeliveredClaimPackageGauntletStep>,
    ) -> ProcessDeliveredClaimPackageReport {
        InviteAdmissionCeremony::new(self, store).process_delivered_claim_package_validated(
            state,
            binding,
            request,
            claimant_profile_key,
            completed_steps,
        )
    }
}
