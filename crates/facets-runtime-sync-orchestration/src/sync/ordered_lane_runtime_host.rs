use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
pub trait OrderedLaneRuntimeHost:
    super::courier_registry_receive_host::CourierRegistryReceiveHost
    + facets_runtime_foundation::RuntimeUnixClockAccess
    + crate::runtime_capabilities::RuntimeReplayDiagnosticsAccess
    + facets_runtime_foundation::RuntimeRemoteAccountAuthority
    + facets_runtime_foundation::RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    + crate::runtime_capabilities::RuntimeReceivedSpaceUpdates
{
    fn received_mls_application_outcome_to_replay(
        &self,
        outcome: facets_store::ReceivedMlsApplicationOutcome,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>;

    fn reserved_document_lane_body_kind(
        envelope: &facets_sync::SyncEnvelope,
        document: &facets_store::SyncOutboxDocumentMetadata,
        space_id: &facets_sync::SpaceId,
    ) -> Option<facets_crypto::ProjectDocumentBodyKind>;

    fn confirm_document_dependency_catchup_after_native_head(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        native_replay_started_at: std::time::Instant,
    );
    fn record_files_tree_checkpoints_after_native_settlement(
        &self,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<
        (),
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    >;
    fn replay_document_lane_for_generation_async<T>(
        &self,
        transport: &mut T,
        config: facets_sync::ReplayApplyConfig,
        authority: &facets_sync::SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: crate::sync::protocol_cycle::RuntimeSyncAuthorityGrantSource,
        relay_cutoff: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReplayApplicationReport,
            facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        String,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    >;
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<facets_runtime_foundation::AuthenticatedTerminalSelfRemovalCommit>,
        crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
    >;
    fn process_joiner_openmls_control_message(
        &self,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, facets_store::StoreError>;
    fn ensure_canonical_derived_space_sync_streams(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        (),
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    >;
    fn background_enqueue_conflicting_carrier_notification(
        &self,
        space_id: facets_sync::SpaceId,
        details: facets_runtime_foundation::ConflictingCarrierNotificationDetails,
    ) -> Result<(), facets_runtime_foundation::BackgroundDenial>;
    fn configured_live_sync_session_connected(&self) -> bool;
    fn live_sync_scope_is_subscribed(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool;
    fn live_sync_actor_handle(
        &self,
    ) -> Result<crate::sync::live::RuntimeLiveSyncActorHandle, crate::sync::RuntimeLiveSyncError>;
    fn live_sync_generation_fence(
        &self,
        generation: u64,
    ) -> crate::sync::live::RuntimeLiveSyncGenerationFence;
    fn commit_replayed_local_openmls_publish_receipt(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
        now_unix_ms: u64,
    ) -> Result<Option<facets_sync::ReplayAppendOutcome>, facets_store::StoreError>;
    fn openmls_sync_application_requires_epoch_catchup(
        &self,
        envelope: &facets_sync::SyncEnvelope,
    ) -> Result<bool, facets_store::StoreError>;
    fn process_openmls_sync_application_message(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, facets_store::StoreError>;
    fn record_openmls_application_persisted(
        &self,
        attempt: Option<facets_runtime_foundation::runtime_foundation::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt>,
    );
    fn validated_projected_document_lane_grant_for_authority(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    >;
    fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    >;
    fn resign_claimed_file_tree_operation_for_current_epoch(
        &self,
        claimed: &crate::sync::protocol_cycle::ClaimedOutboxEpochReauthorContext,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        authority: Option<&facets_sync::SyncAuthorityState>,
    ) -> Result<
        Option<crate::sync::protocol_cycle::FileTreeOperationEpochResign>,
        facets_store::StoreError,
    >;
    fn reauthor_claimed_document_lane_body(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
        payload_bytes: Vec<u8>,
    ) -> Result<facets_sync::SyncEnvelope, facets_runtime_foundation::DocumentLaneAuthorshipError>;
    fn author_openmls_application_message_for_grant_at_sequence(
        &self,
        update: facets_store::NewOpaqueUpdate,
        grant: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        lane_sequence: u64,
        logical_sequence: u64,
        logical_kind: facets_crypto::EnvelopeKind,
        issued_at_unix_ms: u64,
    ) -> Result<
        facets_runtime_foundation::PreparedMlsApplicationOutboxMessage,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    >;
    fn openmls_application_diagnostic_attempt(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        public_epoch: u64,
        loaded_canonical_epoch: u64,
    ) -> Option<facets_runtime_foundation::runtime_foundation::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt>;
    fn product_sync_service_generation_matches(&self, generation: u64) -> bool;
    fn ensure_live_sync_generation_current(
        &self,
        generation: u64,
    ) -> Result<(), crate::sync::RuntimeLiveSyncError>;
    fn document_lane_reseal_for_claimed_row(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
    ) -> Result<
        facets_store::SyncOutboxReseal,
        facets_runtime_foundation::DocumentLaneAuthorshipError,
    >;
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::RuntimeSyncStartError>;
}
