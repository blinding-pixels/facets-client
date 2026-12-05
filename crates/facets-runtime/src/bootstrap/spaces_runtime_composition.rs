use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::spaces::removed_member_catchup::record_removed_member_catchup_transition;
use crate::spaces::SpacesStructureReceiveCourierHost;
use crate::spaces::{
    RuntimeSpaces, SpacesAdmissionExecutionHost, SpacesMlsPublicationHost, SpacesRuntimeHost,
    SpacesStructureExchangeHost,
};
use crate::sync::gates::PersistedSpaceGrantObservation;
use crate::sync::membership_authority_catchup::MembershipAuthorityCatchupProgress;
use crate::sync::membership_authority_catchup::{
    AuthorityFrontierStepProgress, MembershipAuthorityCatchupContext,
    MembershipAuthorityCatchupError, MembershipSyncProgressObservation,
};
use crate::FacetsRuntime;
use crate::LocalRuntimeState;
use crate::{
    AsyncMlsArtifactReadTransport, AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError,
    RuntimeCloudSessionRequestFence, RuntimeProductSyncContext, RuntimeStoreAccessError,
    RuntimeSyncConfig, RuntimeSyncStartError,
};
use facets_runtime_foundation::runtime_authority::selection_lifecycle::clear_runtime_projection_for_space;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::select_runtime_space;
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::{
    AuthorityChangeCatchUp, AuthorityChangeCatchUpError, AuthorityChangeFreeze,
    AuthorityChangeFreezeReceipt, CatchUp, ControlPublication, FrozenRelayHeads, RelayAcceptance,
    SpaceAuthorityChangeDelivery,
};
use facets_runtime_foundation::{
    AsyncMembershipReconciliationTransport, MembershipReconciliationDrainError,
};
use facets_sync::RelayClientError;
use facets_sync::RelayFailureClass;
use facets_sync::{AsyncRelayTransport, SyncAuthorityState};

impl FacetsRuntime {
    pub fn refuse_membership_change_while_offline(&self) -> Result<(), RuntimeStoreAccessError> {
        if crate::cloud_session::configured_account_recovery_relay_config()
            .and_then(|configured| crate::sync::relay_reachable_through(None, configured))
            .is_err_and(|error| error.relay_unreachable())
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::RelayUnavailable,
            });
        }
        Ok(())
    }

    pub async fn refuse_membership_change_without_cloud_session(
        &self,
    ) -> Result<(), RuntimeStoreAccessError> {
        let reason = match self
            .cloud_session()
            .configured_cloud_relay_config_with_fence()
            .await
        {
            Ok(_)
            | Err(
                crate::RuntimeCloudRelayConfigError::MissingRelayConfig
                | crate::RuntimeCloudRelayConfigError::RelayConfig(_),
            ) => return Ok(()),
            Err(crate::RuntimeCloudRelayConfigError::AccountVerification(error)) => {
                crate::SyncGateRefusal::from(error)
            }
            Err(crate::RuntimeCloudRelayConfigError::CloudSession(error)) => {
                crate::SyncGateRefusal::from(error)
            }
        };
        Err(RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        })
    }

    pub fn spaces(&self) -> RuntimeSpaces<'_, Self> {
        RuntimeSpaces::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.space_project_structure_mutation,
            &self.join_bundle_sends,
            self,
        )
    }
}

impl SpacesRuntimeHost for FacetsRuntime {
    fn spaces_security_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, facets_runtime_foundation::SecurityFailure>
    {
        self.security.current_context()
    }
    fn spaces_validate_publish_authority(
        &self,
        binding: &facets_runtime_foundation::RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
    ) -> Result<(), facets_runtime_foundation::SecurityFailure> {
        let context = self.security.current_context()?;
        if context.account_subject != binding.account_id {
            return Err(facets_runtime_foundation::SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.security
                .record_runtime_operation_error(error.diagnostic());
            facets_runtime_foundation::SecurityFailure::new(
                crate::SecurityFailureCode::StoreUnavailable,
            )
        })?;
        crate::bootstrap::store_access::space_authority_in_store(
            &self.security,
            store.as_mut(),
            binding,
            Some(&context.device_binding_id),
            crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::SpaceGrant {
                space_id: &grant.space_id,
                publish: true,
            },
        )
        .space_authority_grant()
        .map(|_| ())
        .map_err(|reason| match reason {
            crate::runtime_foundation::space_grant_contracts::SpaceNotAllowed::Capability(
                failure,
            )
            | crate::runtime_foundation::space_grant_contracts::SpaceNotAllowed::PublishDenied(
                failure,
            ) => failure,
            _ => facets_runtime_foundation::SecurityFailure::new(
                crate::SecurityFailureCode::SpaceCapabilityMismatch,
            ),
        })
    }
    fn spaces_recovery_proof_epoch(&self) -> ([u8; 16], u64) {
        self.recovery_phrase_sessions.reveal_proof_epoch()
    }
    fn spaces_consume_recovery_proof(
        &self,
        proof: &crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<(), facets_runtime_foundation::FreshProofRequired> {
        self.recovery_phrase_sessions.consume_fresh_proof(proof)
    }
    fn spaces_admission_lease_received_at(&self, mutation: &str) -> Option<std::time::Instant> {
        self.invite_orchestration.admission_lease_grant(mutation)
    }
    fn spaces_clear_admission_lease(&self, mutation: &str) {
        self.invite_orchestration
            .clear_admission_lease_grant(mutation)
    }
    fn spaces_upload_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        request: &facets_sync::SpaceAdmissionDocumentPartsUploadRequest,
    ) -> Result<facets_sync::SpaceAdmissionDocumentPartsUploadResponse, facets_sync::RelayClientError>
    {
        use crate::cloud_session::BlockingAdmissionDocumentPartsUploadTransport;
        self.sync
            .relay_blocking_http_client()
            .and_then(|client| {
                crate::cloud_session::BlockingAdmissionDocumentPartsUploadClient::prepare(
                    std::sync::Arc::clone(&self.diagnostics),
                    &client,
                    &configured.relay_config,
                    space_id,
                    request,
                )
            })
            .and_then(|relay| {
                crate::cloud_session::CloudSessionFencedSyncTransport::new(
                    std::sync::Arc::clone(&self.cloud_session_authority),
                    configured.cloud_session_fence.clone(),
                    relay,
                )
                .upload_admission_document_parts()
            })
    }

    fn spaces_fetch_join_bundle_lane_heads(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        scope_id: &facets_sync::ScopeId,
        native_lane_id: &str,
        document_lane_id: &str,
    ) -> Result<facets_runtime_foundation::JoinBundleLaneHeads, facets_sync::RelayClientError> {
        let config = configured.relay_config.clone();
        crate::cloud_session::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(&self.cloud_session_authority),
            configured.cloud_session_fence.clone(),
            (),
        )
        .within_session_fence(|_| {
            crate::sync::join_bundle_relay_lane_heads::fetch_join_bundle_relay_lane_heads(
                config,
                scope_id,
                native_lane_id,
                document_lane_id,
            )
        })
    }

    fn spaces_list_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
    ) -> Result<Vec<facets_sync::SpaceAdmissionDocumentPartListing>, facets_sync::RelayClientError>
    {
        let config = configured.relay_config.clone();
        crate::cloud_session::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(&self.cloud_session_authority),
            configured.cloud_session_fence.clone(),
            (),
        )
        .within_session_fence(|_| {
            crate::sync::join_bundle_relay_lane_heads::list_join_bundle_relay_parts(
                config,
                space_id,
                target_epoch,
            )
        })
    }

    fn spaces_delete_own_unfinished_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        parts: Vec<facets_sync::SpaceAdmissionDocumentPartDigest>,
    ) -> Result<(), facets_sync::RelayClientError> {
        let config = configured.relay_config.clone();
        crate::cloud_session::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(&self.cloud_session_authority),
            configured.cloud_session_fence.clone(),
            (),
        )
        .within_session_fence(|_| {
            crate::sync::join_bundle_relay_lane_heads::delete_own_unfinished_join_bundle_relay_parts(
                config,
                space_id,
                target_epoch,
                parts,
            )
        })
    }

    fn spaces_record_sync_progress_fixed_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        crate::sync::product_sync_progress::record_sync_progress_fixed_cause(
            &self.spaces(),
            stage,
            error_class,
            retryable,
        )
    }
    fn spaces_removal_proof_window_elapsed(
        &self,
        now_unix_ms: u64,
        first_observed_unix_ms: Option<u64>,
    ) -> bool {
        crate::sync::product_sync_progress::removal_proof_window_elapsed(
            now_unix_ms,
            first_observed_unix_ms,
        )
    }
    fn spaces_classify_document_lane_admission(
        &self,
        facts: facets_runtime_foundation::DocumentLaneAdmissionFacts,
    ) -> facets_runtime_foundation::DocumentLaneAdmissionPhase {
        crate::sync::product_sync_progress::classify_document_lane_admission(facts)
    }
    fn spaces_package_mls_commit_artifact_upload(
        &self,
        identity: facets_runtime_foundation::MlsCommitStreamIdentity<'_>,
        commit_bytes: Vec<u8>,
        trigger: facets_runtime_foundation::MlsCommitArtifactTrigger,
    ) -> Result<
        facets_store::NewSyncMlsArtifactUpload,
        facets_runtime_foundation::MlsCommitArtifactPackagingRejected,
    > {
        crate::mls::mls_membership_commit_artifact_packaging::package_mls_commit_artifact_upload(
            identity,
            commit_bytes,
            trigger,
        )
    }
    fn spaces_removal_freeze_head_stream_ids(
        &self,
        space_id: &facets_sync::SpaceId,
        native_stream_id: &str,
    ) -> [String; 2] {
        crate::project_documents::removal_freeze_head_stream_ids(space_id, native_stream_id)
    }
    fn spaces_removal_manifest_signed_message(
        &self,
        manifest: &facets_sync::RemovalManifest,
        remover_device_id: &str,
    ) -> Vec<u8> {
        facets_authority_judge::removal_manifest_signed_message(manifest, remover_device_id)
    }
    fn spaces_next_local_surface_stream_id(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<String, facets_runtime_foundation::RuntimeStoreAccessError> {
        crate::bootstrap::store_access::next_local_surface_stream_id(scope_id)
    }
    fn spaces_submit_artifacts_from_candidate_upload(
        &self,
        upload: &facets_store::NewSyncMlsArtifactUpload,
    ) -> Result<Vec<facets_sync::SubmitMlsArtifact>, facets_store::StoreError> {
        crate::sync::space_membership_mls_artifact_transport::submit_artifacts_from_candidate_upload(
            &self.diagnostics,
            upload,
        )
    }
    fn spaces_runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<facets_runtime_foundation::SpaceSyncGrant, facets_runtime_foundation::SecurityFailure>
    {
        facets_runtime_security_engine::runtime_grant_from_stored(grant)
    }
    fn spaces_is_pre_admitted_expiry_removal(&self, client_mutation_id: &str) -> bool {
        crate::runtime_authority::is_pre_admitted_expiry_removal(client_mutation_id)
    }
    fn spaces_sync_store_error_to_start_error(
        &self,
        error: facets_store::StoreError,
    ) -> facets_runtime_foundation::RuntimeSyncStartError {
        crate::sync::configured_relay_sync::sync_store_error_to_start_error(
            &self.diagnostics,
            error,
        )
    }
    fn spaces_files_runtime_error_to_store_access(
        &self,
        error: facets_runtime_foundation::FilesRuntimeError,
    ) -> crate::RuntimeStoreAccessError {
        crate::files::files_runtime_error_to_store_access(error)
    }
    fn clear_removed_space_runtime_selection(&self, removed_space_id: &facets_sync::SpaceId) {
        self.sync.note_remote_change_pending_presentation();
        let (mut state, state_was_poisoned) = match self.authority.lock_transition_state() {
            Ok(state) => (state, false),
            Err(poisoned) => (poisoned.into_inner(), true),
        };
        let (mut selection, selection_was_poisoned) =
            match self.authority.lock_transition_selection() {
                Ok(selection) => (selection, false),
                Err(poisoned) => (poisoned.into_inner(), true),
            };
        let removed_selected_space = selection
            .space_grant()
            .as_ref()
            .is_some_and(|grant| grant.space_id == *removed_space_id);
        clear_runtime_projection_for_space(&mut selection, &(removed_space_id).clone());
        if removed_selected_space {
            selection.replace_space_grant(None);
            selection.replace_sync_enrolled(None);
            selection.replace_runtime_material(None);
            if matches!(
                *state,
                LocalRuntimeState::LocalStoreOpen
                    | LocalRuntimeState::SyncEnrolled
                    | LocalRuntimeState::RuntimeMaterialReady
            ) {
                *state = LocalRuntimeState::LocalStoreOpen;
            }
        }
        if state_was_poisoned {
            self.authority.clear_transition_state_poison();
        }
        if selection_was_poisoned {
            self.authority.clear_transition_selection_poison();
        }
        if state_was_poisoned || selection_was_poisoned {
            record_removed_member_catchup_transition(
                &self.diagnostics,
                crate::RuntimeDiagnosticStage::SELF_REMOVAL_RUNTIME_SELECTION,
                "completed",
            );
        }
    }
    fn refresh_membership_runtime_selection(
        &self,
        authority: &facets_store::NewSyncAuthorityState,
    ) -> Result<(), facets_store::StoreError> {
        self.authority
            .refresh_runtime_selection_for_authority(authority)
    }
}

impl SpacesMlsPublicationHost for FacetsRuntime {
    fn authorize_prepared_runtime_control_epoch_transition(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        prepared: &crate::mls::epoch_advance::PreparedRuntimeControlEpochTransition,
        lock_error_state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        self.mls()
            .authorize_prepared_runtime_control_epoch_transition(store, prepared, lock_error_state)
    }

    fn prepare_runtime_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: facets_store::NewSyncAuthorityState,
        grant_provenance: Option<facets_store::NewAuthorityGrantProvenanceRecord>,
        frozen_native_relay_sequence: Option<u64>,
        artifact_uploads: Vec<facets_store::NewSyncMlsArtifactUpload>,
        keying_created_at_unix_ms: u64,
    ) -> Result<
        crate::mls::epoch_advance::PreparedRuntimeControlEpochTransition,
        crate::RuntimeStoreAccessError,
    > {
        self.mls().prepare_runtime_control_epoch_transition(
            keying_epoch,
            authority,
            grant_provenance,
            frozen_native_relay_sequence,
            artifact_uploads,
            keying_created_at_unix_ms,
        )
    }
    fn prepare_space_closure_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: facets_store::NewSyncAuthorityState,
        artifact: facets_store::NewSyncMlsArtifactUpload,
        job: &facets_store::StoredSpaceMembershipReconciliationJob,
    ) -> Result<
        crate::mls::epoch_advance::PreparedRuntimeControlEpochTransition,
        crate::RuntimeStoreAccessError,
    > {
        self.mls().prepare_space_closure_control_epoch_transition(
            keying_epoch,
            authority,
            artifact,
            job,
        )
    }
}

impl SpacesStructureExchangeHost for FacetsRuntime {
    fn current_persisted_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .current_persisted_space_grant_for_sync_path(scope_id, stream_id)
    }
    fn enroll_space_derived_streams_if_absent(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.shared_surfaces()
            .enroll_space_derived_streams_if_absent(space_id)
    }
    fn join_bundle_sealer(
        &self,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        target_epoch: u64,
        signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    ) -> Result<crate::project_documents::JoinBundleSealer, facets_store::StoreError> {
        self.project_documents()
            .join_bundle_sealer(grant, target_epoch, signer)
    }
    fn join_bundle_files_tree_state(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<u8>, crate::FilesRuntimeError> {
        self.files().prepare_join_bundle_files_tree_state(space_id)
    }
    fn project_current_space_authority(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<crate::spaces_read_model::ProjectedSpaceAuthority, crate::RuntimeStoreAccessError>
    {
        self.spaces_read_model()
            .project_current_space_authority(space_id)
    }
    fn space_cleanup_status(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<&'static str>, facets_store::StoreError> {
        self.files().space_cleanup_status(space_id)
    }
}

impl SpacesAdmissionExecutionHost for FacetsRuntime {
    fn background_enqueue_membership_retry_notification(
        &self,
        notification_id: String,
        space_id: facets_sync::SpaceId,
        route_path: String,
        title: String,
        body: String,
        action_id: String,
    ) -> Result<(), crate::BackgroundDenial> {
        self.background()
            .background_enqueue_membership_retry_notification(
                notification_id,
                space_id,
                route_path,
                title,
                body,
                action_id,
            )
    }

    fn spaces_enqueue_member_removal_stuck_notice(
        &self,
        space_id: facets_sync::SpaceId,
        removal_job_id: &str,
    ) -> Result<(), crate::BackgroundDenial> {
        self.background()
            .background_enqueue_membership_removal_stuck_notification(space_id, removal_job_id)
    }

    fn replay_opaque_updates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<facets_store::StoredOpaqueUpdate>, facets_store::StoreError> {
        self.replay_opaque_updates(scope_id, stream_id, after_sequence, limit)
    }
    fn select_created_space_grant(
        &self,
        grant: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    ) -> Result<(), &'static str> {
        let mut state = self
            .authority
            .lock_transition_state()
            .map_err(|std::sync::PoisonError { .. }| "runtime-state-unavailable")?;
        let mut selection = self
            .authority
            .lock_transition_selection()
            .map_err(|std::sync::PoisonError { .. }| "runtime-selection-projections-unavailable")?;
        *state = select_runtime_space(&mut selection, grant, *state);
        Ok(())
    }
    fn clear_deleted_space_selection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), &'static str> {
        self.authority.clear_deleted_space_selection(space_id)
    }
}

impl SpacesStructureReceiveCourierHost for FacetsRuntime {}

impl crate::spaces::SpacesMembershipRecoveryHost for crate::FacetsRuntime {
    fn sign_account_scope_closed_notice(
        &self,
        envelope: facets_crypto::ScopeClosedNotice,
    ) -> Result<
        Result<facets_crypto::SignedScopeClosedNotice, facets_crypto::ScopeClosedNoticeError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_crypto::sign_scope_closed_notice(
                root,
                facets_crypto::INITIAL_SPACE_MEMBER_KEY_GENERATION,
                envelope,
            )
        })
    }
    fn load_sync_authority_from_store(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<SyncAuthorityState, RuntimeSyncStartError> {
        self.load_sync_authority_from_store(scope_id, stream_id, expected_epoch)
    }
    fn request_space_frozen_head_catch_up_pulls(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) {
        self.request_space_catch_up_pulls(space_id, now_unix_ms);
    }
    fn spaces_request_claimed_invite_admission_retry(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) {
        self.request_space_invite_admission(space_id, now_unix_ms)
    }
    fn apply_local_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        closed_at_epoch: u64,
    ) -> Result<(), MlsArtifactReceiveError> {
        self.apply_local_space_closure(scope_id, stream_id, closed_at_epoch)
    }
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, RuntimeStoreAccessError> {
        self.mls().native_outer_stream_id_for_space(space_id)
    }
    fn membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        self.membership_lifecycle_space_grant_for_space(space_id)
    }
    fn membership_lifecycle_product_sync_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError> {
        self.courier_service()
            .membership_lifecycle_product_sync_context_for_grant(grant)
    }
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError> {
        self.load_deferred_space_closure(scope_id, stream_id)
    }
    fn apply_authenticated_terminal_self_removal_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError> {
        self.apply_authenticated_terminal_self_removal_commit(proof)
    }
    fn observe_sync_progress_membership(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<MembershipSyncProgressObservation, RuntimeSyncStartError> {
        crate::sync::RuntimeSyncAuthorityProgression::lifecycle_observe_sync_progress_membership(
            &(self).sync_authority_progression(),
            scope_id,
            stream_id,
        )
    }
    fn authority_catchup_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<MembershipAuthorityCatchupContext, RuntimeSyncStartError> {
        crate::sync::RuntimeSyncAuthorityProgression::lifecycle_authority_catchup_context_for_grant(
            &(self).sync_authority_progression(),
            grant,
        )
    }
    fn advance_next_authority_frontier_step_after_entitled_replay_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<AuthorityFrontierStepProgress, MembershipAuthorityCatchupError>,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        async move {
            crate::sync::RuntimeSyncAuthorityProgression::lifecycle_advance_next_authority_frontier_step_after_entitled_replay_with_transport_async(&(self).sync_authority_progression(), transport, config, live_generation, budget).await
        }
    }
    fn observe_membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PersistedSpaceGrantObservation, RuntimeSyncStartError> {
        self.observe_membership_lifecycle_space_grant_for_space(space_id)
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
    async fn drain_scoped_invite_upload_for_sync_progress<T>(
        &self,
        mut transport: T,
        space_id: facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<
        Result<
            facets_runtime_foundation::InviteRelayPackageUploadSyncProgressOutcome,
            tokio::task::JoinError,
        >,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    >
    where
        T: crate::InvitePackageRelayTransport<Error = RelayClientError> + Send + 'static,
    {
        let worker = self
            .invites()
            .invite_relay_package_upload_worker_for_sync_progress()?;
        Ok(
            tokio::task::spawn_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
                move || {
                    worker.drain_one_scoped_invite_relay_package_upload_for_sync_progress(
                        &mut transport,
                        &space_id,
                        now_unix_ms,
                    )
                },
            ))
            .await,
        )
    }
    fn advance_next_authority_frontier_for_sync_progress_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<
            MembershipAuthorityCatchupProgress,
            crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
        >,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        async move {
            crate::sync::RuntimeSyncAuthorityProgression::lifecycle_advance_next_authority_frontier_for_sync_progress_with_transport_async(&(self).sync_authority_progression(), transport, config, live_generation, budget).await
        }
    }
}

impl SpaceAuthorityChangeDelivery for FacetsRuntime {
    fn publish_control<T>(
        &self,
        grant: &SpaceSyncGrant,
        transport: &mut T,
        now_unix_ms: u64,
        attempt_count: u64,
    ) -> impl std::future::Future<
        Output = Result<ControlPublication, MembershipReconciliationDrainError<RelayClientError>>,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::publish_authority_change_control(
            &self.diagnostics,
            &self.store,
            grant,
            transport,
            now_unix_ms,
            attempt_count,
        )
    }
    fn freeze_for_authority_change<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: AuthorityChangeFreeze,
    ) -> impl std::future::Future<Output = Result<AuthorityChangeFreezeReceipt, RelayClientError>>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::freeze_authority_change_at_relay(
            space_id, transport, request,
        )
    }
    fn catch_up_through<T>(
        &self,
        transport: &mut T,
        request: AuthorityChangeCatchUp,
    ) -> impl std::future::Future<Output = Result<CatchUp, AuthorityChangeCatchUpError>>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        async move {
            Box::pin(
                self.sync_authority_progression()
                    .deliver_authority_change_catchup(
                        &self.ordered_lane_engine(),
                        transport,
                        request,
                    ),
            )
            .await
        }
    }

    fn catch_up_through_blocking(
        &self,
        scope_id: &facets_sync::ScopeId,
        frozen_heads: &FrozenRelayHeads,
    ) -> Result<Option<facets_runtime_foundation::FrozenHeadAhead>, facets_store::StoreError> {
        crate::sync::space_authority_change_delivery::probe_authority_change_heads(
            &self.diagnostics,
            &self.store,
            scope_id,
            frozen_heads,
        )
    }

    fn unresolved_authority_change_cutoff(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
    ) -> Result<Option<facets_runtime_foundation::FrozenHeadAhead>, MlsArtifactReceiveError> {
        crate::sync::removed_device_row_line::unresolved_removal_authoring_cut(
            &self.diagnostics,
            &self.store,
            scope_id,
            stream_id,
            frozen_heads,
        )
    }
    fn submit_reconciliation<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: facets_sync::SpaceMembershipReconciliationRequest,
    ) -> impl std::future::Future<Output = Result<RelayAcceptance, RelayClientError>>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::submit_authority_change_to_relay(
            space_id, transport, request,
        )
    }
    fn submit_closure_reconciliation<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: facets_sync::SpaceClosureReconciliationRequest,
    ) -> impl std::future::Future<
        Output = Result<
            RelayAcceptance<facets_sync::SpaceClosureReconciliationResponse>,
            RelayClientError,
        >,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::submit_authority_closure_to_relay(
            space_id, transport, request,
        )
    }
    fn fetch_authority_change_roster<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
    ) -> impl std::future::Future<
        Output = Result<facets_sync::SpaceMembershipRosterResponse, RelayClientError>,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::fetch_membership_reconciliation_roster(
            space_id, transport,
        )
    }
    fn classify_authority_change_failure<T>(
        &self,
        transport: &T,
        error: &RelayClientError,
    ) -> RelayFailureClass
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::space_authority_change_delivery::classify_membership_relay_failure(
            transport, error,
        )
    }
    fn reserve_admission_epoch<
        T: facets_runtime_foundation::cloud_session::transport::BlockingEpochReservationTransport,
    >(
        &self,
        transport: T,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, RelayClientError> {
        crate::sync::space_authority_change_delivery::send_admission_epoch_reservation(transport)
    }
    fn preflight_admission<
        T: facets_runtime_foundation::cloud_session::transport::BlockingMembershipPreflightTransport,
    >(
        &self,
        transport: T,
    ) -> Result<facets_sync::SpaceAdmissionPreflightResponse, RelayClientError> {
        crate::sync::space_authority_change_delivery::send_admission_preflight(transport)
    }
    fn submit_admission_reconciliation<T: facets_runtime_foundation::cloud_session::transport::BlockingMembershipReconciliationTransport>(&self, transport: T) -> Result<facets_sync::SpaceMembershipReconciliationResponse, RelayClientError>{
        crate::sync::space_authority_change_delivery::send_admission_reconciliation(transport)
    }
}
