use crate::sync::SyncAuthorityProgressionHost;
impl crate::FacetsRuntime {
    pub(crate) fn sync_authority_progression(
        &self,
    ) -> crate::sync::RuntimeSyncAuthorityProgression<'_, Self> {
        crate::sync::RuntimeSyncAuthorityProgression::new(
            &self.cloud_session_authority,
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            self,
        )
    }
    pub(crate) fn ensure_local_surface_sync_alignment_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        self.sync_authority_progression()
            .ensure_local_surface_sync_alignment_for_stream(scope_id, stream_id, accepted_epoch)
    }

    pub(crate) fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::RuntimeSyncStartError> {
        self.sync_authority_progression()
            .ensure_product_service_sync_gates(scope_id, stream_id, accepted_epoch)
    }

    pub(crate) fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .persisted_space_grant_for_authority(scope_id, stream_id, accepted_epoch)
    }

    pub(crate) fn membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .membership_lifecycle_space_grant_for_space(space_id)
    }
    pub(crate) fn observe_membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::sync::gates::PersistedSpaceGrantObservation,
        crate::sync::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .observe_membership_lifecycle_space_grant_for_space(space_id)
    }

    pub(crate) fn ensure_active_space_capability(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::RuntimeSyncStartError> {
        self.sync_authority_progression()
            .ensure_active_space_capability(scope_id, stream_id, accepted_epoch)
    }

    pub(crate) fn process_joiner_welcome_mls_artifacts_response_for_candidate(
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
        crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
    > {
        self.sync_authority_progression()
            .process_joiner_welcome_mls_artifacts_response_for_candidate(
                space_id,
                account_subject,
                participant_id,
                device_id,
                device_binding_id,
                key_package_sha256,
                response,
            )
    }


    pub(crate) fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit>, crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>{
        self.sync_authority_progression()
            .load_deferred_space_closure(scope_id, stream_id)
    }
    pub(crate) fn apply_authenticated_terminal_self_removal_commit(
        &self,
        proof: crate::sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>
    {
        self.sync_authority_progression()
            .apply_authenticated_terminal_self_removal_commit(proof)
    }
}
impl SyncAuthorityProgressionHost for crate::FacetsRuntime {
    fn configured_recipient_key_package_pool_transport(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl facets_runtime_foundation::RecipientKeyPackagePoolTransport<
            Error = facets_sync::RelayClientError,
        >,
        facets_sync::RelayClientError,
    > {
        crate::HttpIdentityAssertionPublicationClient::new(
            config,
            self.sync.relay_blocking_http_client()?,
            std::sync::Arc::clone(&self.diagnostics),
        )
    }

    fn current_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.security.current_context()
    }
    fn generate_invite_key_package_material(
        &self,
        participant_id: &str,
        mls_leaf_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
        reuse: facets_crypto::KeyPackageReuse,
    ) -> Result<facets_crypto::OpenMlsKeyPackageMaterial, crate::SecurityFailure> {
        self.security.generate_invite_key_package_material(
            participant_id,
            mls_leaf_signer,
            device_identity_certificate_bytes,
            mls_leaf_certificate_bytes,
            reuse,
        )
    }
    fn validate_projected_sync_authority(
        &self,
        store: &crate::LocalStoreHandle,
        binding: &crate::RuntimeAccountBinding,
        grant: &crate::SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<(), crate::SecurityFailure> {
        self.security
            .validate_projected_sync_authority(store, binding, grant, authority)
    }
    fn validate_projected_sync_authority_for_entitlement(
        &self,
        store: &crate::LocalStoreHandle,
        binding: &crate::RuntimeAccountBinding,
        grant: &crate::SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<(), crate::SecurityFailure> {
        self.security
            .validate_projected_sync_authority_for_entitlement(
                store,
                binding,
                grant,
                authority,
                entitlement,
            )
    }
    fn runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<crate::SpaceSyncGrant, crate::SecurityFailure> {
        facets_runtime_security_engine::runtime_grant_from_stored(grant)
    }
    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError> {
        self.projected_document_lane_grant_for_sync_path(scope_id, stream_id)
    }
    fn projected_document_lane_grant_for_entitlement(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<
        Option<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    > {
        self.projected_document_lane_grant_for_entitlement(scope_id, stream_id, entitlement)
    }
    fn load_identity_assertion_publication_snapshot(
        &self,
        account_subject: &str,
    ) -> Result<Option<crate::identity::identity_assertion_publication::RuntimeIdentityAssertionPublicationSnapshot>, crate::runtime_foundation::command_status::RuntimeCommandReport>{
        self.identity()
            .load_identity_assertion_publication_snapshot(account_subject)
    }
    fn load_document_lane_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        self.load_document_lane_sync_authority(scope_id, stream_id, expected_epoch, entitlement)
    }
    fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        self.load_sync_authority(scope_id, stream_id, expected_epoch)
    }
    fn replay_remote_updates_after_mls_keying_catchup_async<T>(
        &self,
        transport: &mut T,
        config: facets_sync::ReplayApplyConfig,
        authority: facets_sync::SyncAuthorityState,
        live_generation: Option<u64>,
        document_removal_cutoff: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReplayApplicationReport,
            facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.replay_remote_updates_after_mls_keying_catchup_async(
            transport,
            config,
            authority,
            live_generation,
            document_removal_cutoff,
        )
    }
    async fn replay_native_lane_for_terminal_removal_boundary_async<T>(
        &self,
        transport: &mut T,
        config: facets_sync::ReplayApplyConfig,
        authority: &facets_sync::SyncAuthorityState,
        terminal_epoch: u64,
        relay_cutoff: Option<u64>,
        removes_this_device: bool,
        live_generation: Option<u64>,
        now_unix_ms: u64,
        authority_grant_source: crate::sync::protocol_cycle::RuntimeSyncAuthorityGrantSource,
    ) -> Result<
        facets_sync::ReplayApplicationReport,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.replay_native_lane_for_terminal_removal_boundary_async(
            transport,
            config,
            authority,
            terminal_epoch,
            relay_cutoff,
            removes_this_device,
            live_generation,
            now_unix_ms,
            authority_grant_source,
        )
        .await
    }

    fn record_recipient_join_local_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.invites()
            .record_recipient_join_local_failure(stage, error_class)
    }
    async fn next_received_epoch_transition_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> Result<
        crate::mls::mls_received_epoch_application::TransitionStep,
        crate::sync::MlsArtifactReceiveError,
    >
    where
        T: crate::sync::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized,
    {
        Box::pin(self.mls().next_received_epoch_transition_async(
            scope_id,
            stream_id,
            target_device_id,
            transport,
            live_generation,
            self.sync.pruned_history_snapshot(scope_id),
        ))
        .await
    }
    async fn apply_control_after_installed_keying_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> Result<
        crate::mls::mls_received_epoch_application::TransitionStep,
        crate::sync::MlsArtifactReceiveError,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::sync::AsyncMlsArtifactReadTransport
            + ?Sized,
    {
        self.mls()
            .apply_control_after_installed_keying_async(
                scope_id,
                stream_id,
                target_device_id,
                transport,
                live_generation,
                self.sync.pruned_history_snapshot(scope_id),
            )
            .await
    }
    fn note_lane_history_gap(&self, scope_id: &facets_sync::ScopeId) {
        self.sync.record_lane_history_gap(scope_id)
    }
    fn pruned_history_coverage_hint(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Option<facets_runtime_foundation::PrunedHistorySnapshot> {
        self.sync.pruned_history_snapshot(scope_id)
    }
    fn mark_authenticated_terminal_self_removal_pending(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError>
    {
        crate::spaces::RuntimeSpaces::lifecycle_mark_authenticated_terminal_self_removal_pending(
            &self.spaces(),
            scope_id,
            stream_id,
            accepted_epoch,
        )
    }
    fn complete_self_removal_after_authenticated_terminal_commit_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        live_generation: Option<u64>,
        proof: crate::AuthenticatedTerminalSelfRemovalCommit,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<
            crate::spaces::removed_member_catchup::RemovedMemberCatchupProgress,
            crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        async move {
            crate::spaces::RuntimeSpaces::lifecycle_complete_self_removal_after_authenticated_terminal_commit_with_transport_async(&self.spaces(),transport,config,live_generation,proof,budget).await
        }
    }
    fn security_removal_cutoff_for_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<
        facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::RemovalCommitCutoff,
        crate::MlsArtifactReceiveError,
    >{
        self.mls()
            .removal_cutoff_for_commit(scope_id, stream_id, artifact)
    }
}
