pub trait SyncAuthorityProgressionHost:
    crate::runtime_capabilities::SpaceAuthorityChangeDelivery
    + facets_runtime_foundation::RuntimeUnixClockAccess
    + facets_runtime_foundation::RuntimeSpaceAccessTransition
    + facets_runtime_foundation::RuntimeRemoteAccountAuthority
    + crate::runtime_capabilities::RuntimeProviderAvailability
    + facets_runtime_foundation::RuntimeRelayAccess
    + facets_runtime_foundation::RuntimeDeviceAuthorityAccess
    + crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    + facets_runtime_foundation::RuntimeSpaceAuthorityGuard
{
    fn configured_recipient_key_package_pool_transport(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<
        impl facets_runtime_foundation::RecipientKeyPackagePoolTransport<
            Error = facets_sync::RelayClientError,
        >,
        facets_sync::RelayClientError,
    >;

    fn current_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure>;
    fn generate_invite_key_package_material(
        &self,
        participant_id: &str,
        mls_leaf_signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
        reuse: facets_crypto::KeyPackageReuse,
    ) -> Result<facets_crypto::OpenMlsKeyPackageMaterial, crate::SecurityFailure>;
    fn validate_projected_sync_authority(
        &self,
        store: &crate::LocalStoreHandle,
        binding: &crate::RuntimeAccountBinding,
        grant: &crate::SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<(), crate::SecurityFailure>;
    fn validate_projected_sync_authority_for_entitlement(
        &self,
        store: &crate::LocalStoreHandle,
        binding: &crate::RuntimeAccountBinding,
        grant: &crate::SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<(), crate::SecurityFailure>;
    fn runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<crate::SpaceSyncGrant, crate::SecurityFailure>;

    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError>;
    fn projected_document_lane_grant_for_entitlement(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<
        Option<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    >;
    fn load_identity_assertion_publication_snapshot(
        &self,
        account_subject: &str,
    ) -> Result<
        Option<facets_runtime_foundation::RuntimeIdentityAssertionPublicationSnapshot>,
        crate::runtime_foundation::command_status::RuntimeCommandReport,
    >;
    fn load_document_lane_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;
    fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;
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
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn replay_native_lane_for_terminal_removal_boundary_async<T>(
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
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReplayApplicationReport,
            facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn record_recipient_join_local_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
    );
    fn next_received_epoch_transition_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::TransitionStep,
            crate::sync::MlsArtifactReceiveError,
        >,
    >
    where
        T: facets_runtime_foundation::AsyncMlsArtifactReadTransport
            + facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + ?Sized;
    fn apply_control_after_installed_keying_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::TransitionStep,
            crate::sync::MlsArtifactReceiveError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + facets_runtime_foundation::AsyncMlsArtifactReadTransport
            + ?Sized;
    fn note_lane_history_gap(&self, scope_id: &facets_sync::ScopeId);
    fn pruned_history_coverage_hint(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Option<facets_runtime_foundation::PrunedHistorySnapshot>;
    fn mark_authenticated_terminal_self_removal_pending(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError>;
    fn complete_self_removal_after_authenticated_terminal_commit_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        live_generation: Option<u64>,
        proof: crate::AuthenticatedTerminalSelfRemovalCommit,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::RemovedMemberCatchupProgress,
            crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
    fn security_removal_cutoff_for_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<
        facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::RemovalCommitCutoff,
        crate::MlsArtifactReceiveError,
    >;
}
