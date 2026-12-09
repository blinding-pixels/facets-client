use crate::cloud_session::RuntimeCloudRelayConfig;
use crate::spaces::atomic_admission::AdmissionLeaseSendCheck;
use crate::sync::recipient_key_package_pool::RecipientKeyPackagePoolReplenishmentReport;
use crate::FacetsRuntime;
use crate::{
    MembershipReconciliationDrainError, RuntimeCloudRelayConfigError,
    RuntimeCloudSessionRequestFence,
};
use facets_crypto::*;
use facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_runtime_foundation::runtime_foundation::invite_admission_api_values::*;
use facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::*;
use facets_runtime_foundation::*;
use facets_runtime_foundation::{LocalStoreHandle, SecurityFailure};
use facets_runtime_invites::{
    InviteAdmissionCoordinatorHost, InviteArrivalPresentationHost, InviteOrchestrationRuntimeHost,
    RuntimeInviteOrchestration,
};
use facets_store::*;
use facets_store::{StoreError, StoredSpaceMembershipReconciliationJob};
use facets_sync::RelayClientError;
use facets_sync::{
    SpaceMembershipReconciliationProof, SpaceMembershipReconciliationRequest,
    SpaceMembershipReconciliationResponse,
};

impl InviteAdmissionCoordinatorHost for FacetsRuntime {
    fn compensate_invite_admission_through_spaces(
        &self,
        space_id: &facets_sync::SpaceId,
        inviter_participant_id: &str,
        member_id: &str,
        admission_authority_event_id: &str,
        rejected_admission_epoch: u64,
    ) -> Result<
        crate::spaces::space_membership_transition::RejectedAdmissionCompensation,
        crate::RuntimeStoreAccessError,
    > {
        crate::spaces::RuntimeSpaces::lifecycle_compensate_rejected_space_member_admission(
            &self.spaces(),
            space_id,
            inviter_participant_id,
            member_id,
            admission_authority_event_id,
            rejected_admission_epoch,
        )
    }
    fn settle_rejected_atomic_admission_candidate(
        &self,
        reconciliation_job_id: &str,
        reason: &crate::InviteAdmissionRefusal,
    ) -> Result<(), crate::InviteAdmissionRefusal> {
        self.spaces()
            .settle_rejected_atomic_admission_candidate(reconciliation_job_id, reason)
    }
    fn staged_atomic_admission_for_source(
        &self,
        space_id: &facets_sync::SpaceId,
        source_kind: facets_store::AuthorityGrantSourceKind,
        source_record_id: &str,
    ) -> Result<Option<facets_store::SpaceMembershipEpochTransition>, crate::InviteAdmissionRefusal>
    {
        self.spaces()
            .staged_atomic_admission_for_source(space_id, source_kind, source_record_id)
    }
    fn stage_atomic_admission_candidate(
        &self,
        authoring: crate::spaces::atomic_admission::AtomicAdmissionAuthoring<'_>,
        reconciliation_job: impl FnOnce(
            &facets_store::NewSyncAuthorityState,
            u64,
        ) -> Result<
            facets_store::NewSpaceMembershipReconciliationJob,
            crate::InviteAdmissionRefusal,
        >,
    ) -> Result<crate::spaces::atomic_admission::StagedAtomicAdmission, crate::InviteAdmissionRefusal>
    {
        self.spaces()
            .stage_atomic_admission_candidate(authoring, reconciliation_job)
    }
    fn request_join_bundle_send(
        &self,
        key: facets_runtime_foundation::JoinBundleSendKey,
        recipient: Option<String>,
    ) -> Result<facets_runtime_foundation::JoinBundleSendRequestOutcome, facets_store::StoreError>
    {
        self.spaces().request_join_bundle_send(key, recipient)
    }
    fn remove_space_member(
        &self,
        request: crate::RemoveSpaceMemberRequest,
    ) -> Result<crate::SpaceMembershipMutationOutcome, crate::RuntimeStoreAccessError> {
        self.spaces().remove_space_member(request)
    }
    fn preflight_claimed_invite_relay_admission(
        &self,
        binding: &crate::RuntimeAccountBinding,
        invite: &facets_store::StoredInviteAuthorityRecord,
        relay_base_url: Option<&str>,
    ) -> Result<(), crate::InviteAdmissionRefusal> {
        self.invites()
            .preflight_claimed_invite_relay_admission(binding, invite, relay_base_url)
    }
    fn reserve_atomic_admission_epoch(
        &self,
        binding: &crate::RuntimeAccountBinding,
        space_id: &facets_sync::SpaceId,
        base_epoch: u64,
        client_mutation_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, crate::InviteAdmissionRefusal> {
        self.reserve_atomic_admission_epoch(
            binding,
            space_id,
            base_epoch,
            client_mutation_id,
            relay_base_url,
        )
    }
    fn settle_staged_atomic_admission(
        &self,
        binding: &crate::RuntimeAccountBinding,
        job: &facets_store::NewSpaceMembershipReconciliationJob,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, crate::InviteAdmissionRefusal> {
        self.settle_staged_atomic_admission(binding, job, relay_base_url)
    }
    fn persist_space_membership_relay_roster_projection(
        &self,
        roster: &facets_sync::SpaceMembershipRosterResponse,
    ) -> Result<(), crate::MembershipReconciliationDrainError<facets_sync::RelayClientError>> {
        self.spaces()
            .persist_space_membership_relay_roster_projection(roster)
    }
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
        crate::sync::space_membership_mls_artifact_transport::JoinerWelcomeMlsArtifactsOutcome,
        crate::MlsArtifactReceiveError,
    > {
        self.process_joiner_welcome_mls_artifacts_response_for_candidate(
            space_id,
            account_subject,
            participant_id,
            device_id,
            device_binding_id,
            key_package_sha256,
            response,
        )
    }
    fn replay_joiner_authority_bootstrap_control_async<T, D>(
        &self,
        transport: &mut T,
        _decryptor: &D,
        config: facets_sync::ReplayApplyConfig,
    ) -> impl std::future::Future<
        Output = Result<
            crate::sync::protocol_cycle::JoinerBootstrapControlOutcome,
            facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
        D: facets_sync::EnvelopeDecryptor,
    {
        async move {
            self.ordered_lane_engine()
                .replay_joiner_authority_bootstrap_control_async(transport, _decryptor, config)
                .await
        }
    }
}

impl InviteArrivalPresentationHost for FacetsRuntime {
    fn background_note_space_local_work_retracted(&self, space_id: facets_sync::SpaceId) {
        self.background()
            .background_note_space_local_work_retracted(space_id)
    }
    fn background_enqueue_invite_processed_notification(&self, invite_id: &str) {
        self.runtime_authority()
            .background_enqueue_invite_processed_notification(invite_id)
    }
    fn background_enqueue_invite_received_notification(&self, invite_id: &str) {
        self.runtime_authority()
            .background_enqueue_invite_received_notification(invite_id)
    }
    fn background_enqueue_invite_accepted_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    ) {
        self.runtime_authority()
            .background_enqueue_invite_accepted_notification(invite_id, space_id)
    }
    fn background_enqueue_invite_space_closed_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    ) {
        self.runtime_authority()
            .background_enqueue_invite_space_closed_notification(invite_id, space_id)
    }
    fn tell_inviter_invite_was_not_sent(
        &self,
        space_id: &facets_sync::SpaceId,
        invite_id: &str,
        recipient_email: Option<&str>,
    ) -> Result<(), crate::BackgroundDenial> {
        self.background()
            .background_enqueue_invite_not_sent_notification(space_id, invite_id, recipient_email)
    }
    fn cleanup_file_plaintext_for_scope(
        &self,
        scope_id: Option<&facets_sync::ScopeId>,
        authority_state: facets_store::FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.files()
            .cleanup_file_plaintext_for_scope(scope_id, authority_state, cleanup_reason)
    }
}

impl InviteOrchestrationRuntimeHost for FacetsRuntime {
    fn space_epoch_owner(&self) -> &facets_runtime_foundation::SpaceEpochOwner {
        &self.space_epoch_owner
    }
    fn returning_space_device_label(
        &self,
        space_id: &facets_sync::SpaceId,
        device_binding_id: &str,
    ) -> Result<
        String,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::returning_device_space_label(
                root,
                space_id.as_str(),
                device_binding_id,
            )
        })
    }

    fn open_sealed_space_directory(
        &self,
        revision: u64,
        sealed: &[u8],
    ) -> Result<facets_crypto::Zeroizing<Vec<u8>>, crate::RuntimeDiagnosticErrorClass> {
        match self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::open_own_account_record(
                root,
                facets_crypto::AccountSealedRecordKind::SpaceDirectory,
                revision,
                sealed,
            )
        }) {
            Ok(opened) => opened
                .map_err(facets_runtime_foundation::account_sealed_record_error_diagnostic_class),
            Err(error) => Err(error.reason.diagnostic_class()),
        }
    }

    fn forget_join_bundle_send(
        &self,
        key: &facets_runtime_foundation::runtime_foundation::spaces_join_bundle_send_contracts::JoinBundleSendKey,
    ) {
        self.spaces().forget_completed_join_bundle_send(key);
    }

    fn frozen_head_lane_cursor(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<u64, StoreError> {
        crate::sync::removed_device_row_line::frozen_head_lane_cursor(store, scope_id, stream_id)
    }
    fn reconciliation_request_from_job(
        &self,
        job: &NewSpaceMembershipReconciliationJob,
        proof: Option<SpaceMembershipReconciliationProof>,
    ) -> Result<SpaceMembershipReconciliationRequest, StoreError> {
        crate::spaces::space_membership_relay_reconciliation::reconciliation_request_from_job(
            job, proof,
        )
    }
    fn validate_membership_reconciliation_acceptance(
        &self,
        job: &NewSpaceMembershipReconciliationJob,
        response: &SpaceMembershipReconciliationResponse,
    ) -> Result<(), RuntimeStoreAccessError> {
        crate::spaces::space_membership_relay_reconciliation::validate_membership_reconciliation_acceptance(job, response)
    }
    fn align_local_account_authority_to_pinned_generation(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
        pinned_authority_generation: u64,
    ) -> Result<(), SecurityFailure> {
        facets_runtime_security_engine::align_local_account_authority_to_pinned_generation(
            store,
            account_subject,
            account_binding_public_key,
            pinned_authority_generation,
        )
    }
    fn recipient_key_package_pool_operation(&self) -> &'static str {
        crate::sync::recipient_key_package_pool::RECIPIENT_KEY_PACKAGE_POOL_OPERATION
    }

    type PreAdmissionTransport = facets_runtime_invites::PreAdmissionRelayClient<
        crate::HttpIdentityAssertionPublicationClient,
        crate::HttpInvitePackageRelayClient,
    >;

    fn note_claimed_invite_join_attempt(&self, now_unix_ms: u64) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)
        else {
            return;
        };
        if let Err(error) = store.record_recipient_join_attempt(now_unix_ms) {
            self.diagnostics.record_store_error_causes(
                crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                &error,
            );
        }
    }
    fn claimed_invite_join_last_attempt(&self) -> Option<u64> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)
        else {
            return None;
        };
        match store.load_recipient_join_last_attempt() {
            Ok(last_attempt) => last_attempt,
            Err(error) => {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::CLAIMED_INVITE_JOIN_COMPLETION,
                    &error,
                );
                None
            }
        }
    }
    fn rotate_completed_invite_acknowledgements(
        &self,
        invite_ids: Vec<String>,
        limit: usize,
    ) -> Vec<String> {
        self.sync
            .rotate_completed_invite_acknowledgements(invite_ids, limit)
    }
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError> {
        self.sync.configured_relay_http_client(config)
    }
    fn configured_invite_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + Send + 'static,
        facets_sync::RelayClientError,
    > {
        self.sync.configured_invite_relay_http_client(
            config,
            crate::bootstrap::invite_relay_jwks_fetch(),
            std::sync::Arc::clone(&self.diagnostics),
        )
    }

    fn ensure_verified_account_for_remote_authority(
        &self,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        crate::runtime_capabilities::RuntimeRemoteAccountAuthority::ensure_verified_account_for_remote_authority(self)
    }
    fn invite_relay_reachable(
        &self,
        transport: Option<&mut (dyn crate::MlsArtifactReadTransport + '_)>,
    ) -> Result<(), facets_sync::RelayClientError> {
        crate::sync::relay_reachable_through(
            transport,
            crate::cloud_session::configured_account_recovery_relay_config()?,
        )
    }
    fn configured_cloud_relay_config_for_sync_context(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        crate::runtime_capabilities::RuntimeRelayAccess::configured_cloud_relay_config_for_sync_context(self)
    }
    fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> impl std::future::Future<
        Output = Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>,
    > + Send {
        crate::runtime_capabilities::RuntimeRelayAccess::configured_cloud_relay_config_with_fence(
            self,
        )
    }
    fn current_relay_control_plane_headers<E>(
        &self,
    ) -> Result<
        facets_sync::RelayControlPlaneHeaders,
        crate::RuntimeIdentityAssertionPublicationError<E>,
    > {
        crate::runtime_capabilities::RuntimeRelayAccess::current_relay_control_plane_headers(self)
    }
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    ) {
        crate::runtime_capabilities::RuntimeRelayAccess::record_runtime_relay_failure(
            self, operation, stage, error,
        )
    }
    fn load_local_certified_device_authority_for_participant(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<
        crate::mls::device_authority::LocalCertifiedDeviceAuthority,
        crate::RuntimeStoreAccessError,
    > {
        crate::runtime_capabilities::RuntimeDeviceAuthorityAccess::load_local_certified_device_authority_for_participant(self ,account_subject, device_id, device_binding_id, participant_id, state)
    }
    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError> {
        crate::runtime_capabilities::RuntimeDeviceAuthorityAccess::current_local_device_id_for_state(
            self,
            account_subject,
            state,
        )
    }
    fn countersigned_identity_assertion_bytes_for_runtime(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
    > {
        crate::runtime_capabilities::RuntimeIdentityAssertionAccess::countersigned_identity_assertion_bytes_for_runtime(self ,account_subject)
    }
    fn fetch_published_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        account_subject: &str,
    ) -> Result<Vec<u8>, crate::RuntimeIdentityAssertionPublicationError<T::Error>>
    where
        T: crate::IdentityAssertionPublicationTransport + ?Sized,
    {
        crate::runtime_capabilities::RuntimeIdentityAssertionAccess::fetch_published_countersigned_identity_assertion_with_transport(self ,transport, account_subject)
    }
    fn record_sync_progress_fixed_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        crate::sync::product_sync_progress::record_sync_progress_fixed_cause(
            self,
            stage,
            error_class,
            retryable,
        )
    }
    fn record_sync_progress_store_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &StoreError,
    ) {
        crate::sync::product_sync_progress::record_sync_progress_store_cause(self, stage, error)
    }
    fn invite_upload_relay_call_timeout(&self) -> std::time::Duration {
        crate::sync::product_sync_progress::RecoveryWallBudget::wall_budget()
            / crate::sync::product_sync_progress::INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM
    }
    fn invite_upload_retry_attention_ms(&self) -> u64 {
        crate::sync::product_sync_progress::SYNC_PROGRESS_RETRY_ATTENTION_MS
    }

    fn delivered_invite_open_seat_label(
        &self,
    ) -> fn(&[u8], &crate::RuntimeDiagnosticsRecorder) -> Result<String, String> {
        |package_bytes, diagnostics| {
            facets_runtime_security_engine::open_seat_label_for_delivered_package(package_bytes)
                .map_err(|error| {
                    diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,
                        crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_OPEN_SEAT_LABEL_INVALID,
                        match &error {facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Package(reason)=>crate::RuntimeDiagnosticErrorClass::invite_upload_delivered_material_diagnostic_class(*reason),facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Capability(_)=>delivered_invite_mailbox_error_class(error.clone()),facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Mailbox(_)=>delivered_invite_mailbox_error_class(error.clone())},
                        false,
                    );
                    format!("{error:?}")
                })
        }
    }
    fn invite_recipient_identity_verifier(
        &self,
    ) -> std::sync::Arc<dyn facets_runtime_invites::InviteRecipientIdentityVerifier> {
        std::sync::Arc::new(InviteRecipientIdentityVerification {
            diagnostics: std::sync::Arc::clone(&self.diagnostics),
            security: std::sync::Arc::clone(&self.security),
            store: std::sync::Arc::clone(&self.store),
        })
    }
    fn member_display_name_from_profile(
        &self,
        first_name: Option<&str>,
        last_name: Option<&str>,
    ) -> Option<facets_crypto::MemberDisplayName> {
        crate::identity::member_presentation::member_display_name_from_profile(
            first_name, last_name,
        )
    }

    fn invite_relay_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + Send + 'static,
        facets_sync::RelayClientError,
    > {
        self.sync.configured_invite_relay_http_client(
            config,
            crate::bootstrap::invite_relay_jwks_fetch(),
            std::sync::Arc::clone(&self.diagnostics),
        )
    }
    fn relay_mls_artifact_reader(
        &self,
        config: facets_sync::RelayClientConfig,
        control_plane_headers: facets_sync::RelayControlPlaneHeaders,
    ) -> Result<impl crate::MlsArtifactReadTransport, facets_sync::RelayClientError> {
        self.configured_relay_mls_artifact_reader(config, control_plane_headers)
    }
    fn prepare_membership_preflight(
        &self,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionPreflightRequest,
    ) -> Result<
        impl facets_runtime_foundation::cloud_session::transport::BlockingMembershipPreflightTransport,
        facets_sync::RelayClientError,
    > {
        crate::cloud_session::BlockingMembershipPreflightClient::prepare(
            std::sync::Arc::clone(&self.diagnostics),
            &*self.sync.relay_blocking_http_client()?,
            config,
            space_id,
            request,
        )
    }
    fn prepare_epoch_reservation(
        &self,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::ScopeEpochReservationRequest,
    ) -> Result<
        impl facets_runtime_foundation::cloud_session::transport::BlockingEpochReservationTransport,
        facets_sync::RelayClientError,
    > {
        crate::cloud_session::BlockingEpochReservationClient::prepare(
            std::sync::Arc::clone(&self.diagnostics),
            &*self.sync.relay_blocking_http_client()?,
            config,
            space_id,
            request,
        )
    }
    fn prepare_membership_reconciliation(&self, config: &facets_sync::RelayClientConfig, space_id: &facets_sync::SpaceId, request: facets_sync::SpaceMembershipReconciliationRequest) -> Result<impl facets_runtime_foundation::cloud_session::transport::BlockingMembershipReconciliationTransport, facets_sync::RelayClientError>{
        crate::cloud_session::BlockingMembershipReconciliationClient::prepare(
            std::sync::Arc::clone(&self.diagnostics),
            &*self.sync.relay_blocking_http_client()?,
            config,
            space_id,
            request,
        )
    }

    fn prepare_pre_admission_transport(
        &self,
        configured: facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
    ) -> Result<
        crate::CloudSessionFencedSyncTransport<Self::PreAdmissionTransport>,
        crate::InviteAdmissionRefusal,
    > {
        let assertions =
            self.sync.relay_blocking_http_client().and_then(|client| crate::HttpIdentityAssertionPublicationClient::new(configured.relay_config.clone(), client, std::sync::Arc::clone(&self.diagnostics)))
                .map_err(|error| {

self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE, crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SECURITY_PREADMISSION_ASSERTION_RELAY_CLIENT, crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()), false);
crate::InviteAdmissionRefusal::RelayConfigInvalid
})?;
        let invites = self.sync.configured_invite_relay_http_client(
            configured.relay_config,
            crate::bootstrap::invite_relay_jwks_fetch(),
            std::sync::Arc::clone(&self.diagnostics),
        )
        .map_err(|error| {

self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE, crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SECURITY_PREADMISSION_INVITE_RELAY_CLIENT, crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()), false);
crate::InviteAdmissionRefusal::RelayConfigInvalid
})?;
        Ok(crate::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(&self.cloud_session_authority),
            configured.cloud_session_fence,
            facets_runtime_invites::PreAdmissionRelayClient::new(assertions, invites),
        ))
    }

    fn build_delivered_invite_envelope_package_bytes(
        &self,
        store: &LocalStoreHandle,
        invite: &NewInviteAuthorityRecord,
        claim_secret_preimage: &[u8],
        space_display_name: &str,
        inviter_display_name: Option<&str>,
    ) -> Result<Vec<u8>, SecurityFailure> {
        let inviter_wake_address = self
            .current_push_wake_secret()
            .ok_or(SecurityFailure::new(
                crate::SecurityFailureCode::PlatformUnlockRequired,
            ))?
            .address();
        let member_registration_token = self
            .account()
            .with_host_local_root(|root| {
                facets_runtime_security_engine::invite_member_registration_token(
                    root,
                    &invite.invite_id,
                )
                .to_vec()
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::INVITER_ENVELOPE_SOURCE_LOAD,
                    error,
                );
                SecurityFailure::new(crate::SecurityFailureCode::PlatformUnlockRequired)
            })?;
        self.security.build_delivered_invite_envelope_package_bytes(
            store,
            invite,
            claim_secret_preimage,
            &member_registration_token,
            space_display_name,
            inviter_display_name,
            inviter_wake_address,
        )
    }
    fn inviter_push_wake(&self) -> std::sync::Arc<dyn Fn(String) + Send + Sync> {
        let sync_service_host = self.sync_service_host.clone();
        std::sync::Arc::new(move |address| {
            sync_service_host.owe_push_wake_alone(
                facets_sync::relay::transport::push_wake::PushWake {
                    address,
                    kind: facets_sync::relay::transport::push_wake::PushWakeKind::Alert,
                },
            );
        })
    }
    fn own_push_wake_address(&self) -> Option<String> {
        self.current_push_wake_secret()
            .map(|secret| secret.address())
    }
    fn issued_invite_admission_mailbox_capability(
        &self,
        invite_id: &str,
    ) -> Result<String, SecurityFailure> {
        self.account()
            .with_host_local_root(|root| {
                facets_runtime_security_engine::invite_admission_mailbox_capability_for_issued_invite(
                    root, invite_id,
                )
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    error,
                );
                SecurityFailure::new(
                    crate::SecurityFailureCode::PlatformUnlockRequired,
                )
            })?
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_local_failure(
                        "invite-membership-admission",
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        facets_runtime_invites::envelope_crypto_error_diagnostic_class(&error),
                        false,
                    );
                SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
            })
    }
    fn delivered_invite_admission_mailbox_capability(
        &self,
        delivered_envelope_package_bytes: &[u8],
    ) -> Result<String, SecurityFailure> {
        facets_runtime_security_engine::invite_admission_mailbox_capability_for_delivered_package(
            delivered_envelope_package_bytes,
        )
        .map_err(|error| self.record_delivered_invite_mailbox_failure(error))
    }
    fn seal_issued_invite_admission_mailbox_welcome(
        &self,
        invite_id: &str,
        recipient_invite_inbox_public_key: &[u8],
        welcome: &facets_crypto::InviteAdmissionWelcome,
    ) -> Result<Vec<u8>, SecurityFailure> {
        self.account()
            .with_host_local_root(|root| {
                facets_runtime_security_engine::seal_invite_admission_mailbox_welcome_for_issued_invite(
                    root,
                    invite_id,
                    recipient_invite_inbox_public_key,
                    welcome,
                )
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    error,
                );
                SecurityFailure::new(
                    crate::SecurityFailureCode::PlatformUnlockRequired,
                )
            })?
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_local_failure(
                        "invite-membership-admission",
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        delivered_invite_mailbox_error_class(error),
                        false,
                    );
                SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
            })
    }
    fn open_delivered_invite_admission_mailbox_welcome(
        &self,
        delivered_envelope_package_bytes: &[u8],
        sealed_welcome: &[u8],
    ) -> Result<facets_crypto::InviteAdmissionWelcome, SecurityFailure> {
        self.account()
            .with_host_local_root(|root| {
                facets_runtime_security_engine::open_invite_admission_mailbox_welcome_for_delivered_package(
                    root,
                    delivered_envelope_package_bytes,
                    sealed_welcome,
                )
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-discovery",
                    crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                    error,
                );
                SecurityFailure::new(
                    crate::SecurityFailureCode::PlatformUnlockRequired,
                )
            })?
            .map_err(|error| self.record_delivered_invite_mailbox_failure(error))
    }
    fn issued_invite_open_seat_label(&self, invite_id: &str) -> Result<String, SecurityFailure> {
        self.account()
            .with_host_local_root(|root| {
                facets_runtime_security_engine::open_seat_label_for_issued_invite(root, invite_id)
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    error,
                );
                SecurityFailure::new(crate::SecurityFailureCode::PlatformUnlockRequired)
            })?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))
    }
    fn claimed_invite_join_bootstrap_repair_input(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<Option<JoinBootstrapMarkerInput>, SecurityFailure> {
        self.security
            .claimed_invite_join_bootstrap_repair_input(store, invite_id)
    }
    fn claimed_invite_matches_recipient_binding(
        &self,
        invite: &StoredInviteAuthorityRecord,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> bool {
        self.security.claimed_invite_matches_recipient_binding(
            invite,
            account_subject,
            device_id,
            device_binding_id,
        )
    }
    fn complete_claimed_invite_post_reconciliation(
        &self,
        store: &LocalStoreHandle,
        evidence: ClaimedInvitePostCommitEvidence,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure> {
        self.security
            .complete_claimed_invite_post_reconciliation(store, evidence, persisted_epoch)
    }
    fn complete_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        prepared: PreparedDeliveredInviteMaterialization,
        inviter_assertion_bytes: &[u8],
    ) -> Result<bool, SecurityFailure> {
        self.security.complete_delivered_invite_materialization(
            store,
            prepared,
            inviter_assertion_bytes,
        )
    }
    fn current_context(&self) -> Result<VaultProviderContext, SecurityFailure> {
        self.security.current_context()
    }
    fn delivered_claim_package_request_is_complete(
        &self,
        request: &ProcessDeliveredClaimPackageRequest,
    ) -> bool {
        self.security
            .delivered_claim_package_request_is_complete(request)
    }
    fn delivered_invite_claim_lifecycle_state(
        &self,
        state: InviteEnvelopeLifecycleState,
    ) -> Result<InviteEnvelopeLifecycleState, SecurityFailure> {
        self.security.delivered_invite_claim_lifecycle_state(state)
    }
    fn delivered_material_matches_request(
        &self,
        stored_package_bytes: &[u8],
        request_package_bytes: &[u8],
    ) -> bool {
        self.security
            .delivered_material_matches_request(stored_package_bytes, request_package_bytes)
    }
    fn delivered_package_matches_claim_secret(
        &self,
        package: &DeliveredInviteEnvelopePackage,
        claim_secret_preimage: &[u8],
    ) -> bool {
        self.security
            .delivered_package_matches_claim_secret(package, claim_secret_preimage)
    }
    fn delivered_package_matches_invite_id(
        &self,
        package: &DeliveredInviteEnvelopePackage,
        invite_id: &str,
    ) -> bool {
        self.security
            .delivered_package_matches_invite_id(package, invite_id)
    }
    fn durable_acceptance_intent_matches(
        &self,
        package_bytes: &[u8],
        invite: &StoredInviteAuthorityRecord,
        key_package_state: &facets_store::StoredOpenMlsKeyPackageState,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> Result<bool, SecurityFailure> {
        self.security.durable_acceptance_intent_matches(
            package_bytes,
            invite,
            key_package_state,
            account_subject,
            device_id,
            device_binding_id,
        )
    }
    fn finalize_relay_settled_claimed_invite(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
        authority_frontier_id: &str,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure> {
        self.security.finalize_relay_settled_claimed_invite(
            store,
            invite_id,
            authority_frontier_id,
            persisted_epoch,
        )
    }
    fn generate_invite_key_package_material(
        &self,
        participant_id: &str,
        mls_leaf_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
        reuse: facets_crypto::KeyPackageReuse,
    ) -> Result<facets_crypto::OpenMlsKeyPackageMaterial, SecurityFailure> {
        self.security.generate_invite_key_package_material(
            participant_id,
            mls_leaf_signer,
            device_identity_certificate_bytes,
            mls_leaf_certificate_bytes,
            reuse,
        )
    }
    fn invite_processing_authority_event_id(
        &self,
        invite_id: &str,
    ) -> Result<String, SecurityFailure> {
        self.account()
            .with_host_local_root(|root| {
                self.security
                    .invite_processing_authority_event_id(root, invite_id)
            })
            .map_err(|error| {
                self.record_invite_host_local_root_failure(
                    "invite-claim-processing",
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    error,
                );
                SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
            })?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))
    }
    fn issue_recipient_claim_package(
        &self,
        device_identity_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        envelope_id: String,
        claim_secret_preimage: Vec<u8>,
        claimant_identity_assertion_bytes: Vec<u8>,
        claimant_key_package_bytes: Vec<u8>,
        claimant_authority_generation: u64,
        claimant_profile_key_capsule: Vec<u8>,
    ) -> Result<Vec<u8>, SecurityFailure> {
        self.security.issue_recipient_claim_package(
            device_identity_signer,
            envelope_id,
            claim_secret_preimage,
            claimant_identity_assertion_bytes,
            claimant_key_package_bytes,
            claimant_authority_generation,
            claimant_profile_key_capsule,
        )
    }
    fn issue_space_invite(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        record: NewInviteAuthorityRecord,
        relay_package_upload: Option<NewInviteRelayPackageUpload>,
        relay_package_upload_status: facets_store::InviteRelayPackageUploadStatus,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, SecurityFailure> {
        self.security.issue_space_invite(
            store,
            binding,
            record,
            relay_package_upload,
            relay_package_upload_status,
            now_unix_ms,
        )
    }
    fn map_recipient_acceptance_commit_failure(
        &self,
        error: InviteAdmissionError,
    ) -> SecurityFailure {
        self.security.map_recipient_acceptance_commit_failure(error)
    }
    fn openmls_key_package_content_identity_for_acceptance(
        &self,
        key_package_bytes: &[u8],
    ) -> Result<String, SecurityFailure> {
        self.security
            .openmls_key_package_content_identity_for_acceptance(key_package_bytes)
    }
    fn parse_delivered_invite_package_for_recipient(
        &self,
        package_bytes: &[u8],
    ) -> Result<DeliveredInviteEnvelopePackage, SecurityFailure> {
        self.security
            .parse_delivered_invite_package_for_recipient(package_bytes)
    }
    fn pending_invite_matches_recipient_account(
        &self,
        invite: &StoredInviteAuthorityRecord,
        account_subject: &str,
    ) -> bool {
        self.security
            .pending_invite_matches_recipient_account(invite, account_subject)
    }
    fn persist_openmls_key_package_state_for_current_device(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        device_id: &str,
        device_binding_id: &str,
        mls_leaf_signing_public_key: &[u8],
        key_package_bytes: &[u8],
        provider_state_bytes: &[u8],
    ) -> Result<(), SecurityFailure> {
        self.security
            .persist_openmls_key_package_state_for_current_device(
                store,
                binding,
                device_id,
                device_binding_id,
                mls_leaf_signing_public_key,
                key_package_bytes,
                provider_state_bytes,
            )
    }
    fn prepare_claimed_invite_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        invite_id: &str,
    ) -> Result<Option<PreparedClaimedInviteAdmission>, SecurityFailure> {
        self.security.prepare_claimed_invite_admission(
            store,
            binding,
            current_device_binding_id,
            invite_id,
        )
    }
    fn prepare_member_return_admission(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<PreparedMemberReturnAdmission, SecurityFailure> {
        self.security.prepare_member_return_admission(
            store,
            binding,
            current_device_binding_id,
            request_id,
            now_unix_ms,
        )
    }
    fn prepare_delivered_invite_materialization(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<Option<PreparedDeliveredInviteMaterialization>, SecurityFailure> {
        self.security.prepare_delivered_invite_materialization(
            store,
            binding,
            invite_id,
            delivered_envelope_package_bytes,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
        )
    }
    fn process_delivered_claim_package_validated(
        &self,
        store: &LocalStoreHandle,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
        binding: &RuntimeAccountBinding,
        request: ProcessDeliveredClaimPackageRequest,
        claimant_profile_key: Vec<u8>,
        completed_steps: Vec<crate::DeliveredClaimPackageGauntletStep>,
    ) -> ProcessDeliveredClaimPackageReport {
        self.security.process_delivered_claim_package_validated(
            store,
            state,
            binding,
            request,
            claimant_profile_key,
            completed_steps,
        )
    }
    fn processed_claimed_invite_result(
        &self,
        store: &LocalStoreHandle,
        invite_id: &str,
    ) -> Result<InviteClaimResult, SecurityFailure> {
        self.security
            .processed_claimed_invite_result(store, invite_id)
    }
    fn validate_invite_claim_runtime_binding(
        &self,
        context_account_subject: &str,
        context_device_binding_id: &str,
        binding: &RuntimeAccountBinding,
        request: &InviteClaimRequest,
    ) -> Result<(), SecurityFailure> {
        self.security.validate_invite_claim_runtime_binding(
            context_account_subject,
            context_device_binding_id,
            binding,
            request,
        )
    }
    fn validate_recipient_claim_lifecycle(
        &self,
        envelope: &facets_crypto::VerifiedSignedInviteEnvelope,
        lifecycle_state: facets_crypto::InviteEnvelopeLifecycleState,
        claim_secret_preimage: &[u8],
        now_unix_ms: u64,
    ) -> Result<(), SecurityFailure> {
        self.security.validate_recipient_claim_lifecycle(
            envelope,
            lifecycle_state,
            claim_secret_preimage,
            now_unix_ms,
        )
    }
    fn verified_claimant_email_handle(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
    ) -> String {
        self.security.verified_claimant_email_handle(assertion)
    }
    fn verified_claimant_matches_account(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        account_subject: &str,
    ) -> bool {
        self.security
            .verified_claimant_matches_account(assertion, account_subject)
    }
    fn verified_claimant_matches_authority_generation(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        authority_generation: u64,
    ) -> bool {
        self.security
            .verified_claimant_matches_authority_generation(assertion, authority_generation)
    }
    fn verified_claimant_matches_invite_claim(
        &self,
        assertion: &facets_crypto::VerifiedIdentityAssertion,
        invite: &StoredInviteAuthorityRecord,
    ) -> bool {
        self.security
            .verified_claimant_matches_invite_claim(assertion, invite)
    }
    fn verify_countersigned_identity_assertion_for_runtime(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
        diagnostic_operation: &'static str,
        diagnostic_stage: crate::RuntimeDiagnosticStage,
    ) -> Result<VerifiedIdentityAssertion, SecurityFailure> {
        self.security
            .verify_countersigned_identity_assertion_for_runtime(
                store,
                assertion_bytes,
                diagnostic_operation,
                diagnostic_stage,
            )
    }
fn verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
        &self,
        store: &LocalStoreHandle,
        assertion_bytes: &[u8],
    ) -> Result<
        VerifiedIdentityAssertion,
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
    >{
        self.security
            .verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
                store,
                assertion_bytes,
            )
    }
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
    ) -> Result<VerifiedSignedInviteEnvelope, SecurityFailure> {
        self.security
            .verify_delivered_invite_envelope_package_for_acceptance(
                store,
                invitee_account_subject,
                invite,
                package,
                inviter_assertion_bytes,
                now_unix_ms,
                diagnostic_operation,
                diagnostic_stage,
            )
    }
}
impl FacetsRuntime {
    fn record_invite_host_local_root_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    ) {
        self.diagnostics.record_runtime_local_failure(
            operation,
            stage,
            error.reason.diagnostic_class(),
            false,
        );
    }

    pub fn invites(&self) -> RuntimeInviteOrchestration<'_, Self> {
        RuntimeInviteOrchestration::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.cloud_session_authority,
            &self.invite_orchestration,
            self,
        )
    }
}

impl facets_runtime_invites::invite_orchestration_runtime_host::InviteRecoveryExecutionHost
    for crate::FacetsRuntime
{
    fn request_claimed_invite_admission_catch_up(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) {
        self.request_space_invite_admission(space_id, now_unix_ms)
    }
    fn save_invite_space_read_wait(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        self.courier_service()
            .courier_save_invite_space_read_wait(space_id, now_unix_ms)
    }
    fn next_invite_space_read_wait_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        self.courier_service()
            .courier_next_invite_space_read_wait_unix_ms(now_unix_ms)
    }
    fn clear_answered_invite_space_read_waits(
        &self,
        attempted_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        self.courier_service()
            .courier_clear_answered_invite_space_read_waits(attempted_at_unix_ms)
    }
    fn membership_reconciliation_proof_from_store(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<Option<SpaceMembershipReconciliationProof>, StoreError> {
        self.spaces()
            .membership_reconciliation_proof_from_store(job)
    }
    fn complete_relay_accepted_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        control_relay_sequence: Option<u64>,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        self.spaces()
            .complete_relay_accepted_membership_job(job, control_relay_sequence)
    }
    fn replenish_recipient_key_package_pool_against_configured_relay(
        &self,
    ) -> RecipientKeyPackagePoolReplenishmentReport {
        self.sync_authority_progression()
            .replenish_recipient_key_package_pool_against_configured_relay()
    }
    fn admission_lease_send_check(&self, client_mutation_id: &str) -> AdmissionLeaseSendCheck {
        self.spaces().admission_lease_send_check(client_mutation_id)
    }
    fn start_admission_send(
        &self,
        reconciliation_job_id: &str,
        now_unix_ms: u64,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionSendStart,
        facets_store::StoreError,
    >{
        self.spaces()
            .start_admission_send(reconciliation_job_id, now_unix_ms)
    }
    fn configured_cloud_relay_config_from_base_url_at(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        self.cloud_session()
            .configured_cloud_relay_config_from_base_url_at(base_url, now_unix_ms)
    }
    fn clear_current_cloud_session_after_sync_progress_auth_rejection(
        &self,
        auth_rejected: bool,
        cloud_session_fence: &RuntimeCloudSessionRequestFence,
    ) {
        self.courier_service()
            .clear_current_cloud_session_after_sync_progress_auth_rejection(
                auth_rejected,
                cloud_session_fence,
            )
    }
}

struct InviteRecipientIdentityVerification {
    diagnostics: std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    security: std::sync::Arc<crate::SecurityEngine>,
    store: crate::LocalStoreHandle,
}
impl facets_runtime_invites::InviteRecipientIdentityVerifier
    for InviteRecipientIdentityVerification
{
    fn verify_countersigned_identity_assertion_for_runtime_without_diagnostic(&self, assertion_bytes: &[u8]) -> Result<facets_crypto::VerifiedIdentityAssertion,facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError>{
        self.security
            .verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
                &self.store,
                assertion_bytes,
            )
    }
    fn verify_archived_identity_assertion_in_store(&self, store: &mut dyn crate::LocalRuntimeStore, assertion_bytes: &[u8], existing_pin_generation: Option<u64>) -> Result<facets_crypto::VerifiedIdentityAssertion,facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError>{
        crate::identity::clerk_jwks_trust::verify_archived_identity_assertion(
            store,
            assertion_bytes,
            existing_pin_generation,
        )
    }
    fn verify_and_archive_identity_assertion_from_clerk(&self, assertion_bytes: &[u8], expected_issuer_url: &str, key_history_entry_id: &str, presented_jwks_snapshot_bytes: &[u8], directly_fetched_jwks_snapshot_bytes: &[u8], captured_at_unix_ms: u64) -> Result<facets_crypto::VerifiedIdentityAssertion,facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ClerkJwksTrustError>{
        crate::identity::clerk_jwks_trust::verify_and_archive_identity_assertion_from_clerk(
            &self.diagnostics,
            &self.store,
            assertion_bytes,
            expected_issuer_url,
            key_history_entry_id,
            presented_jwks_snapshot_bytes,
            directly_fetched_jwks_snapshot_bytes,
            captured_at_unix_ms,
        )
    }
}

fn invite_admission_mailbox_error_class(
    error: facets_crypto::InviteAdmissionMailboxError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_crypto::InviteAdmissionMailboxError::InvalidRecipientKey
        | facets_crypto::InviteAdmissionMailboxError::InvalidCapability
        | facets_crypto::InviteAdmissionMailboxError::InvalidWelcome => {
            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID
        }
        facets_crypto::InviteAdmissionMailboxError::Malformed => {
            crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_MAILBOX_MALFORMED
        }
        facets_crypto::InviteAdmissionMailboxError::OpenRefused => {
            crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_MAILBOX_OPEN_REFUSED
        }
    }
}

fn delivered_invite_mailbox_error_class(
    error: facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Package(error) => {
            facets_runtime_invites::claimed_invite_relay_settlement::delivered_invite_material_error_class(
                error,
            )
        }
        facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Capability(error) => {
            facets_runtime_invites::envelope_crypto_error_diagnostic_class(&error)
        }
        facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError::Mailbox(error) => {
            invite_admission_mailbox_error_class(error)
        }
    }
}

impl FacetsRuntime {
    fn record_delivered_invite_mailbox_failure(
        &self,
        error: facets_runtime_security_engine::DeliveredInviteMailboxCapabilityError,
    ) -> SecurityFailure {
        let error_class = delivered_invite_mailbox_error_class(error);
        self.diagnostics.record_runtime_local_failure(
            "invite-discovery",
            crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
            error_class,
            false,
        );
        SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
    }
}
