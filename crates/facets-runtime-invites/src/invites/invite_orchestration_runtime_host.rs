use crate::{
    MembershipReconciliationDrainError, RelayClientError, RuntimeCloudRelayConfigError,
    RuntimeCloudSessionRequestFence,
};
use facets_crypto::*;
use facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig;
use facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_runtime_foundation::runtime_foundation::invite_admission_api_values::*;
use facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionLeaseSendCheck;
use facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::*;
use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RecipientKeyPackagePoolReplenishmentReport;
use facets_runtime_foundation::*;
use facets_runtime_foundation::{LocalStoreHandle, SecurityFailure};
use facets_store::*;
use facets_store::{StoreError, StoredSpaceMembershipReconciliationJob};
use facets_sync::{
    SpaceMembershipReconciliationProof, SpaceMembershipReconciliationRequest,
    SpaceMembershipReconciliationResponse,
};

pub trait InviteAdmissionCoordinatorHost {
    fn compensate_invite_admission_through_spaces(
        &self,
        space_id: &facets_sync::SpaceId,
        inviter_participant_id: &str,
        member_id: &str,
        admission_authority_event_id: &str,
        rejected_admission_epoch: u64,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RejectedAdmissionCompensation,
        crate::RuntimeStoreAccessError,
    >;
    fn settle_rejected_atomic_admission_candidate(
        &self,
        reconciliation_job_id: &str,
        reason: &crate::InviteAdmissionRefusal,
    ) -> Result<(), crate::InviteAdmissionRefusal>;
    fn staged_atomic_admission_for_source(
        &self,
        space_id: &facets_sync::SpaceId,
        source_kind: facets_store::AuthorityGrantSourceKind,
        source_record_id: &str,
    ) -> Result<Option<facets_store::SpaceMembershipEpochTransition>, crate::InviteAdmissionRefusal>;
    fn stage_atomic_admission_candidate(
        &self,
        authoring: facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::AtomicAdmissionAuthoring<'_>,
        reconciliation_job: impl FnOnce(
            &facets_store::NewSyncAuthorityState,
            u64,
        ) -> Result<
            facets_store::NewSpaceMembershipReconciliationJob,
            crate::InviteAdmissionRefusal,
        >,
    ) -> Result<facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::StagedAtomicAdmission, crate::InviteAdmissionRefusal>;
    fn request_join_bundle_send(
        &self,
        key: facets_runtime_foundation::runtime_foundation::spaces_join_bundle_send_contracts::JoinBundleSendKey,
        recipient: Option<String>,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::spaces_join_bundle_send_contracts::JoinBundleSendRequestOutcome,
        facets_store::StoreError,
    >;
    fn remove_space_member(
        &self,
        request: crate::RemoveSpaceMemberRequest,
    ) -> Result<crate::SpaceMembershipMutationOutcome, crate::RuntimeStoreAccessError>;
    fn preflight_claimed_invite_relay_admission(
        &self,
        binding: &crate::RuntimeAccountBinding,
        invite: &facets_store::StoredInviteAuthorityRecord,
        relay_base_url: Option<&str>,
    ) -> Result<(), crate::InviteAdmissionRefusal>;
    fn reserve_atomic_admission_epoch(
        &self,
        binding: &crate::RuntimeAccountBinding,
        space_id: &facets_sync::SpaceId,
        base_epoch: u64,
        client_mutation_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, crate::InviteAdmissionRefusal>;
    fn settle_staged_atomic_admission(
        &self,
        binding: &crate::RuntimeAccountBinding,
        job: &facets_store::NewSpaceMembershipReconciliationJob,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, crate::InviteAdmissionRefusal>;
    fn persist_space_membership_relay_roster_projection(
        &self,
        roster: &facets_sync::SpaceMembershipRosterResponse,
    ) -> Result<(), crate::MembershipReconciliationDrainError<facets_sync::RelayClientError>>;
    fn process_joiner_welcome_mls_artifacts_response_for_candidate(
        &self,
        space_id: &facets_sync::SpaceId,
        account_subject: &str,
        participant_id: &str,
        device_id: &str,
        device_binding_id: &str,
        key_package_sha256: &str,
        response: facets_sync::ReadMlsArtifactsForDeviceResponse,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::mls_artifact_read_contracts::JoinerWelcomeMlsArtifactsOutcome,
        crate::MlsArtifactReceiveError,
    >;
    fn replay_joiner_authority_bootstrap_control_async<T, D>(
        &self,
        transport: &mut T,
        _decryptor: &D,
        config: facets_sync::ReplayApplyConfig,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::JoinerBootstrapControlOutcome,
            facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
        D: facets_sync::EnvelopeDecryptor;
}

pub trait InviteArrivalPresentationHost {
    fn background_note_space_local_work_retracted(&self, space_id: facets_sync::SpaceId);
    fn background_enqueue_invite_processed_notification(&self, invite_id: &str);
    fn background_enqueue_invite_received_notification(&self, invite_id: &str);
    fn background_enqueue_invite_accepted_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    );
    fn background_enqueue_invite_space_closed_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    );
    fn tell_inviter_invite_was_not_sent(
        &self,
        space_id: &facets_sync::SpaceId,
        invite_id: &str,
        recipient_email: Option<&str>,
    ) -> Result<(), crate::BackgroundDenial>;
    fn cleanup_file_plaintext_for_scope(
        &self,
        scope_id: Option<&facets_sync::ScopeId>,
        authority_state: facets_store::FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), crate::FilesRuntimeError>;
}

pub trait InviteOrchestrationRuntimeHost:
    crate::runtime_capabilities::SpaceAuthorityChangeDelivery
    + crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    + crate::runtime_capabilities::RuntimeRemoteChangePresentation
    + Sync
    + crate::runtime_capabilities::RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeProviderAvailability
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeAccountBootstrapRead
    + crate::runtime_capabilities::RuntimeOwnDeviceSignOutAccess
    + crate::runtime_capabilities::RuntimeAccountRecordSealing
    + crate::runtime_capabilities::RuntimeInvitedParticipantDerivation
    + InviteAdmissionCoordinatorHost
    + InviteRecoveryExecutionHost
    + InviteArrivalPresentationHost
{
    fn space_epoch_owner(&self) -> &facets_runtime_foundation::SpaceEpochOwner;
    fn returning_space_device_label(
        &self,
        space_id: &facets_sync::SpaceId,
        device_binding_id: &str,
    ) -> Result<
        String,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;

    fn open_sealed_space_directory(
        &self,
        revision: u64,
        sealed: &[u8],
    ) -> Result<facets_crypto::Zeroizing<Vec<u8>>, crate::RuntimeDiagnosticErrorClass>;

    fn forget_join_bundle_send(
        &self,
        key: &facets_runtime_foundation::runtime_foundation::spaces_join_bundle_send_contracts::JoinBundleSendKey,
    );

    fn frozen_head_lane_cursor(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<u64, StoreError>;
    fn reconciliation_request_from_job(
        &self,
        job: &NewSpaceMembershipReconciliationJob,
        proof: Option<SpaceMembershipReconciliationProof>,
    ) -> Result<SpaceMembershipReconciliationRequest, StoreError>;
    fn validate_membership_reconciliation_acceptance(
        &self,
        job: &NewSpaceMembershipReconciliationJob,
        response: &SpaceMembershipReconciliationResponse,
    ) -> Result<(), RuntimeStoreAccessError>;
    fn align_local_account_authority_to_pinned_generation(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
        pinned_authority_generation: u64,
    ) -> Result<(), SecurityFailure>;
    fn recipient_key_package_pool_operation(&self) -> &'static str;

    type PreAdmissionTransport: crate::IdentityAssertionPublicationTransport<Error = facets_sync::RelayClientError>
        + crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError>
        + crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>;

    fn note_claimed_invite_join_attempt(&self, now_unix_ms: u64);
    fn claimed_invite_join_last_attempt(&self) -> Option<u64>;
    fn rotate_completed_invite_acknowledgements(
        &self,
        invite_ids: Vec<String>,
        limit: usize,
    ) -> Vec<String>;
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError>;
    fn configured_invite_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + Send + 'static,
        facets_sync::RelayClientError,
    >;

    fn ensure_verified_account_for_remote_authority(
        &self,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn invite_relay_reachable(
        &self,
        transport: Option<&mut (dyn crate::MlsArtifactReadTransport + '_)>,
    ) -> Result<(), facets_sync::RelayClientError>;
    fn configured_cloud_relay_config_for_sync_context(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>;
    fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> impl std::future::Future<
        Output = Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>,
    > + Send;
    fn current_relay_control_plane_headers<E>(
        &self,
    ) -> Result<
        facets_sync::RelayControlPlaneHeaders,
        crate::RuntimeIdentityAssertionPublicationError<E>,
    >;
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    );
    fn load_local_certified_device_authority_for_participant(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<
        facets_runtime_foundation::LocalCertifiedDeviceAuthority,
        crate::RuntimeStoreAccessError,
    >;
    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError>;
    fn countersigned_identity_assertion_bytes_for_runtime(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
    >;
    fn fetch_published_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        account_subject: &str,
    ) -> Result<Vec<u8>, crate::RuntimeIdentityAssertionPublicationError<T::Error>>
    where
        T: crate::IdentityAssertionPublicationTransport + ?Sized;
    fn record_sync_progress_fixed_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    );
    fn record_sync_progress_store_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &StoreError,
    );
    fn invite_upload_relay_call_timeout(&self) -> std::time::Duration;
    fn invite_upload_retry_attention_ms(&self) -> u64;

    fn invite_recipient_identity_verifier(
        &self,
    ) -> std::sync::Arc<dyn super::InviteRecipientIdentityVerifier>;
    fn delivered_invite_open_seat_label(&self) -> fn(&[u8], &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder) -> Result<String, String>;
    fn member_display_name_from_profile(
        &self,
        first_name: Option<&str>,
        last_name: Option<&str>,
    ) -> Option<facets_crypto::MemberDisplayName>;

    fn invite_relay_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + Send + 'static,
        facets_sync::RelayClientError,
    >;
    fn relay_mls_artifact_reader(
        &self,
        config: facets_sync::RelayClientConfig,
        control_plane_headers: facets_sync::RelayControlPlaneHeaders,
    ) -> Result<impl crate::MlsArtifactReadTransport, facets_sync::RelayClientError>;
    fn prepare_membership_preflight(
        &self,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionPreflightRequest,
    ) -> Result<
        impl facets_runtime_foundation::cloud_session::transport::BlockingMembershipPreflightTransport,
        facets_sync::RelayClientError,
    >;
    fn prepare_epoch_reservation(
        &self,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::ScopeEpochReservationRequest,
    ) -> Result<
        impl facets_runtime_foundation::cloud_session::transport::BlockingEpochReservationTransport,
        facets_sync::RelayClientError,
    >;
    fn prepare_membership_reconciliation(&self, config: &facets_sync::RelayClientConfig, space_id: &facets_sync::SpaceId, request: facets_sync::SpaceMembershipReconciliationRequest) -> Result<impl facets_runtime_foundation::cloud_session::transport::BlockingMembershipReconciliationTransport, facets_sync::RelayClientError>;

    fn prepare_pre_admission_transport(
        &self,
        configured: facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
    ) -> Result<
        crate::CloudSessionFencedSyncTransport<Self::PreAdmissionTransport>,
        crate::InviteAdmissionRefusal,
    >;

    fn build_delivered_invite_envelope_package_bytes(
        &self,
        store: &LocalStoreHandle,
        invite: &NewInviteAuthorityRecord,
        claim_secret_preimage: &[u8],
        space_display_name: &str,
        inviter_display_name: Option<&str>,
    ) -> Result<Vec<u8>, SecurityFailure>;
    fn inviter_push_wake(&self) -> std::sync::Arc<dyn Fn(String) + Send + Sync>;
    fn own_push_wake_address(&self) -> Option<String>;
    fn issued_invite_admission_mailbox_capability(
        &self,
        invite_id: &str,
    ) -> Result<String, SecurityFailure>;
    fn delivered_invite_admission_mailbox_capability(
        &self,
        delivered_envelope_package_bytes: &[u8],
    ) -> Result<String, SecurityFailure>;
    fn seal_issued_invite_admission_mailbox_welcome(
        &self,
        invite_id: &str,
        recipient_invite_inbox_public_key: &[u8],
        welcome: &facets_crypto::InviteAdmissionWelcome,
    ) -> Result<Vec<u8>, SecurityFailure>;
    fn open_delivered_invite_admission_mailbox_welcome(
        &self,
        delivered_envelope_package_bytes: &[u8],
        sealed_welcome: &[u8],
    ) -> Result<facets_crypto::InviteAdmissionWelcome, SecurityFailure>;
    fn issued_invite_open_seat_label(&self, invite_id: &str) -> Result<String, SecurityFailure>;
    fn claimed_invite_join_bootstrap_repair_input(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<Option<JoinBootstrapMarkerInput>, SecurityFailure>;
    fn claimed_invite_matches_recipient_binding(
        &self,
        invite: &StoredInviteAuthorityRecord,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> bool;
    fn complete_claimed_invite_post_reconciliation(
        &self,
        store: &LocalStoreHandle,
        evidence: ClaimedInvitePostCommitEvidence,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure>;
    fn complete_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        prepared: PreparedDeliveredInviteMaterialization,
        inviter_assertion_bytes: &[u8],
    ) -> Result<bool, SecurityFailure>;
    fn current_context(&self) -> Result<VaultProviderContext, SecurityFailure>;
    fn delivered_claim_package_request_is_complete(
        &self,
        request: &ProcessDeliveredClaimPackageRequest,
    ) -> bool;
    fn delivered_invite_claim_lifecycle_state(
        &self,
        state: InviteEnvelopeLifecycleState,
    ) -> Result<InviteEnvelopeLifecycleState, SecurityFailure>;
    fn delivered_material_matches_request(
        &self,
        stored_package_bytes: &[u8],
        request_package_bytes: &[u8],
    ) -> bool;
    fn delivered_package_matches_claim_secret(
        &self,
        package: &DeliveredInviteEnvelopePackage,
        claim_secret_preimage: &[u8],
    ) -> bool;
    fn delivered_package_matches_invite_id(
        &self,
        package: &DeliveredInviteEnvelopePackage,
        invite_id: &str,
    ) -> bool;
    fn durable_acceptance_intent_matches(
        &self,
        package_bytes: &[u8],
        invite: &StoredInviteAuthorityRecord,
        key_package_state: &facets_store::StoredOpenMlsKeyPackageState,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> Result<bool, SecurityFailure>;
    fn finalize_relay_settled_claimed_invite(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
        authority_frontier_id: &str,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure>;
    fn generate_invite_key_package_material(
        &self,
        participant_id: &str,
        mls_leaf_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
        reuse: facets_crypto::KeyPackageReuse,
    ) -> Result<facets_crypto::OpenMlsKeyPackageMaterial, SecurityFailure>;
    fn invite_processing_authority_event_id(
        &self,
        invite_id: &str,
    ) -> Result<String, SecurityFailure>;
    fn issue_recipient_claim_package(
        &self,
        device_identity_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        envelope_id: String,
        claim_secret_preimage: Vec<u8>,
        claimant_identity_assertion_bytes: Vec<u8>,
        claimant_key_package_bytes: Vec<u8>,
        claimant_authority_generation: u64,
        claimant_profile_key_capsule: Vec<u8>,
    ) -> Result<Vec<u8>, SecurityFailure>;
    fn issue_space_invite(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        record: NewInviteAuthorityRecord,
        relay_package_upload: Option<NewInviteRelayPackageUpload>,
        relay_package_upload_status: facets_store::InviteRelayPackageUploadStatus,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, SecurityFailure>;
    fn map_recipient_acceptance_commit_failure(
        &self,
        error: InviteAdmissionError,
    ) -> SecurityFailure;
    fn openmls_key_package_content_identity_for_acceptance(
        &self,
        key_package_bytes: &[u8],
    ) -> Result<String, SecurityFailure>;
    fn parse_delivered_invite_package_for_recipient(
        &self,
        package_bytes: &[u8],
    ) -> Result<DeliveredInviteEnvelopePackage, SecurityFailure>;
    fn pending_invite_matches_recipient_account(
        &self,
        invite: &StoredInviteAuthorityRecord,
        account_subject: &str,
    ) -> bool;
    fn persist_openmls_key_package_state_for_current_device(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        device_id: &str,
        device_binding_id: &str,
        mls_leaf_signing_public_key: &[u8],
        key_package_bytes: &[u8],
        provider_state_bytes: &[u8],
    ) -> Result<(), SecurityFailure>;
    fn prepare_claimed_invite_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        invite_id: &str,
    ) -> Result<Option<PreparedClaimedInviteAdmission>, SecurityFailure>;
    fn prepare_member_return_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<PreparedMemberReturnAdmission, SecurityFailure>;
    fn prepare_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<Option<PreparedDeliveredInviteMaterialization>, SecurityFailure>;
    fn process_delivered_claim_package_validated(
        &self,
        store: &LocalStoreHandle,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
        binding: &RuntimeAccountBinding,
        request: ProcessDeliveredClaimPackageRequest,
        claimant_profile_key: Vec<u8>,
        completed_steps: Vec<crate::DeliveredClaimPackageGauntletStep>,
    ) -> ProcessDeliveredClaimPackageReport;
    fn processed_claimed_invite_result(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<InviteClaimResult, SecurityFailure>;
    fn validate_invite_claim_runtime_binding(
        &self,
        context_account_subject: &str,
        context_device_binding_id: &str,
        binding: &RuntimeAccountBinding,
        request: &InviteClaimRequest,
    ) -> Result<(), SecurityFailure>;
    fn validate_recipient_claim_lifecycle(
        &self,
        envelope: &facets_crypto::VerifiedSignedInviteEnvelope,
        lifecycle_state: facets_crypto::InviteEnvelopeLifecycleState,
        claim_secret_preimage: &[u8],
        now_unix_ms: u64,
    ) -> Result<(), SecurityFailure>;
    fn verified_claimant_email_handle(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
    ) -> String;
    fn verified_claimant_matches_account(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        account_subject: &str,
    ) -> bool;
    fn verified_claimant_matches_authority_generation(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        authority_generation: u64,
    ) -> bool;
    fn verified_claimant_matches_invite_claim(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        invite: &StoredInviteAuthorityRecord,
    ) -> bool;
    fn verify_countersigned_identity_assertion_for_runtime(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedIdentityAssertion, SecurityFailure>;
    fn verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
    ) -> Result<
        VerifiedIdentityAssertion,
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
    >;
    fn verify_delivered_invite_envelope_package_for_acceptance(
        &self,
        store: &LocalStoreHandle,
        invitee_account_subject: &str,
        invite: &StoredInviteAuthorityRecord,
        package: &DeliveredInviteEnvelopePackage,
        inviter_assertion_bytes: &[u8],
        now_unix_ms: u64,
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedSignedInviteEnvelope, SecurityFailure>;
}

pub trait InviteRecoveryExecutionHost {
    fn request_claimed_invite_admission_catch_up(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    );
    fn save_invite_space_read_wait(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;
    fn next_invite_space_read_wait_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;
    fn clear_answered_invite_space_read_waits(
        &self,
        attempted_at_unix_ms: u64,
    ) -> Result<(), StoreError>;
    fn membership_reconciliation_proof_from_store(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<Option<SpaceMembershipReconciliationProof>, StoreError>;
    fn complete_relay_accepted_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        control_relay_sequence: Option<u64>,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>>;
    fn replenish_recipient_key_package_pool_against_configured_relay(
        &self,
    ) -> RecipientKeyPackagePoolReplenishmentReport;
    fn admission_lease_send_check(&self, client_mutation_id: &str) -> AdmissionLeaseSendCheck;
    fn start_admission_send(
        &self,
        reconciliation_job_id: &str,
        now_unix_ms: u64,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionSendStart,
        facets_store::StoreError,
    >;
    fn configured_cloud_relay_config_from_base_url_at(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>;
    fn clear_current_cloud_session_after_sync_progress_auth_rejection(
        &self,
        auth_rejected: bool,
        cloud_session_fence: &RuntimeCloudSessionRequestFence,
    );
}
