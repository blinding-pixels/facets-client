use crate::shared_surfaces::SharedSurfacesRuntimeHost;
use crate::sync::OrderedLaneRuntimeHost;
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
impl crate::FacetsRuntime {
    pub(crate) fn ordered_lane_engine(&self) -> crate::sync::RuntimeOrderedLaneEngine<'_, Self> {
        crate::sync::RuntimeOrderedLaneEngine::new(
            &self.sync,
            &self.courier_dispatch,
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            self,
        )
    }

    pub(crate) async fn replay_native_lane_for_terminal_removal_boundary_async<T>(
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
        self.ordered_lane_engine()
            .replay_native_lane_for_terminal_removal_boundary_async(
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

    pub(crate) async fn replay_remote_updates_after_mls_keying_catchup_async<T>(
        &self,
        transport: &mut T,
        config: facets_sync::ReplayApplyConfig,
        authority: facets_sync::SyncAuthorityState,
        live_generation: Option<u64>,
        document_removal_cutoff: Option<u64>,
    ) -> Result<
        facets_sync::ReplayApplicationReport,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .replay_remote_updates_after_mls_keying_catchup_async(
                transport,
                config,
                authority,
                live_generation,
                document_removal_cutoff,
            )
            .await
    }

    pub fn spawn_eager_document_lane_publish_attempt(
        &self,
        committed: Option<&facets_store::StoredSyncOutboxItem>,
    ) {
        self.ordered_lane_engine()
            .spawn_eager_document_lane_publish_attempt(committed)
    }

    pub fn reconcile_sync_outbox_restart_state(&self) -> Result<u64, facets_store::StoreError> {
        self.ordered_lane_engine()
            .reconcile_sync_outbox_restart_state()
    }
    pub(crate) fn reconcile_sync_outbox_restart_state_after_unlock(
        &self,
    ) -> Result<u64, facets_store::StoreError> {
        self.ordered_lane_engine()
            .reconcile_sync_outbox_restart_state_after_unlock()
    }
    pub(crate) async fn run_sync_cycle_for_service_generation_async<T>(
        &self,
        transport: &mut T,
        config: crate::sync::RuntimeSyncConfig,
        now_unix_ms: u64,
        generation: u64,
        max_consecutive_drain_batches: usize,
        plan: crate::sync::protocol_cycle::LaneExchangePlan,
    ) -> Result<crate::sync::RuntimeSyncCycleReport, crate::sync::RuntimeSyncCycleError<T::Error>>
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .run_sync_cycle_for_service_generation_async(
                transport,
                config,
                now_unix_ms,
                generation,
                max_consecutive_drain_batches,
                plan,
            )
            .await
    }

    pub(crate) fn load_sync_authority_from_store(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, crate::sync::RuntimeSyncStartError> {
        self.ordered_lane_engine().load_sync_authority_from_store(
            scope_id,
            stream_id,
            expected_epoch,
        )
    }
    pub(crate) fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        self.ordered_lane_engine()
            .load_sync_authority(scope_id, stream_id, expected_epoch)
    }
    pub(crate) fn load_document_lane_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        self.ordered_lane_engine()
            .load_document_lane_sync_authority(scope_id, stream_id, expected_epoch, entitlement)
    }
}
impl OrderedLaneRuntimeHost for crate::FacetsRuntime {
    fn received_mls_application_outcome_to_replay(
        &self,
        outcome: facets_store::ReceivedMlsApplicationOutcome,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
        crate::mls::sync_application_messages::received_mls_application_outcome_to_replay(outcome)
    }

    fn reserved_document_lane_body_kind(
        envelope: &facets_sync::SyncEnvelope,
        document: &facets_store::SyncOutboxDocumentMetadata,
        space_id: &facets_sync::SpaceId,
    ) -> Option<facets_crypto::ProjectDocumentBodyKind> {
        crate::project_documents::reserved_document_lane_body_kind(envelope, document, space_id)
    }

    fn confirm_document_dependency_catchup_after_native_head(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        native_replay_started_at: std::time::Instant,
    ) {
        self.courier_service()
            .confirm_document_dependency_catchup_after_native_head(
                scope_id,
                lane_id,
                native_replay_started_at,
            )
    }
    fn record_files_tree_checkpoints_after_native_settlement(
        &self,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<
        (),
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    > {
        self.files()
            .record_files_tree_checkpoints_after_native_settlement(authority)
    }
    async fn replay_document_lane_for_generation_async<T>(
        &self,
        transport: &mut T,
        config: facets_sync::ReplayApplyConfig,
        authority: &facets_sync::SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: crate::sync::protocol_cycle::RuntimeSyncAuthorityGrantSource,
        relay_cutoff: Option<u64>,
    ) -> Result<
        facets_sync::ReplayApplicationReport,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.project_documents()
            .replay_document_lane_for_generation_async(
                transport,
                config,
                authority,
                generation,
                live_generation,
                authority_grant_source,
                relay_cutoff,
            )
            .await
    }
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        String,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    > {
        self.mls().native_outer_stream_id_for_space(space_id)
    }
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit>, crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>{
        self.load_deferred_space_closure(scope_id, stream_id)
    }
    fn process_joiner_openmls_control_message(
        &self,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, facets_store::StoreError> {
        self.mls()
            .process_joiner_openmls_control_message(envelope, public_data)
    }

    fn ensure_canonical_derived_space_sync_streams(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        (),
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    > {
        let derived_streams = [
            (
                facets_sync::files_tree_stream_id(space_id),
                facets_store::MembershipLifecycleMilestone::FilesStreamEnrolled,
            ),
            (
                facets_store::space_operational_stream_id(space_id),
                facets_store::MembershipLifecycleMilestone::SpaceOperationalStreamEnrolled,
            ),
        ];
        for (stream_id, milestone) in derived_streams {
            let grant = match self.persisted_active_space_grant_for_stream(space_id, &stream_id)? {
                Some(grant) => grant,
                None => {
                    self.enroll_derived_sync_stream_from_verified_authority(space_id, &stream_id)?
                }
            };
            self.store
                .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?
                .advance_membership_lifecycle_for_space_epoch(
                    space_id,
                    grant.accepted_epoch,
                    facets_store::MembershipLifecycleObserverRole::Recipient,
                    milestone,
                )
                .map_err(RuntimeStoreAccessError::from)?;
        }
        Ok(())
    }
    fn background_enqueue_conflicting_carrier_notification(
        &self,
        space_id: facets_sync::SpaceId,
        details: crate::background::ConflictingCarrierNotificationDetails,
    ) -> Result<(), crate::background::BackgroundDenial> {
        self.background()
            .background_enqueue_conflicting_carrier_notification(space_id, details)
    }
    fn configured_live_sync_session_connected(&self) -> bool {
        self.configured_live_sync_session_connected()
    }
    fn live_sync_scope_is_subscribed(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool {
        self.live_sync_scope_is_subscribed(scope_id, stream_id)
    }
    fn live_sync_actor_handle(
        &self,
    ) -> Result<crate::sync::live::RuntimeLiveSyncActorHandle, crate::sync::RuntimeLiveSyncError>
    {
        self.courier_service().live_sync_actor_handle()
    }
    fn live_sync_generation_fence(
        &self,
        generation: u64,
    ) -> crate::sync::live::RuntimeLiveSyncGenerationFence {
        self.courier_service()
            .live_sync_generation_fence(generation)
    }
    fn commit_replayed_local_openmls_publish_receipt(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
        now_unix_ms: u64,
    ) -> Result<Option<facets_sync::ReplayAppendOutcome>, facets_store::StoreError> {
        self.mls().commit_replayed_local_openmls_publish_receipt(
            authority,
            envelope,
            relay_sequence,
            native_receive,
            now_unix_ms,
        )
    }
    fn openmls_sync_application_requires_epoch_catchup(
        &self,
        envelope: &facets_sync::SyncEnvelope,
    ) -> Result<bool, facets_store::StoreError> {
        self.mls()
            .openmls_sync_application_requires_epoch_catchup(envelope)
    }
    fn process_openmls_sync_application_message(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, facets_store::StoreError> {
        self.mls()
            .process_openmls_sync_application_message(authority, envelope, public_data)
    }
    fn record_openmls_application_persisted(
        &self,
        attempt: Option<crate::mls::application_diagnostics::OpenMlsApplicationDiagnosticAttempt>,
    ) {
        self.mls().record_openmls_application_persisted(attempt)
    }
    fn validated_projected_document_lane_grant_for_authority(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .validated_projected_document_lane_grant_for_authority(authority, entitlement)
    }
    fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::sync::RuntimeSyncStartError,
    > {
        self.persisted_space_grant_for_authority(scope_id, stream_id, accepted_epoch)
    }
    fn resign_claimed_file_tree_operation_for_current_epoch(
        &self,
        claimed: &crate::sync::protocol_cycle::ClaimedOutboxEpochReauthorContext,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        authority: Option<&facets_sync::SyncAuthorityState>,
    ) -> Result<
        Option<crate::sync::protocol_cycle::FileTreeOperationEpochResign>,
        facets_store::StoreError,
    > {
        self.files()
            .resign_claimed_file_tree_operation_for_current_epoch(claimed, grant, authority)
    }
    fn reauthor_claimed_document_lane_body(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
        payload_bytes: Vec<u8>,
    ) -> Result<facets_sync::SyncEnvelope, crate::project_documents::DocumentLaneAuthorshipError>
    {
        self.project_documents()
            .reauthor_claimed_document_lane_body(claimed, payload_bytes)
    }
    fn author_openmls_application_message_for_grant_at_sequence(
        &self,
        update: facets_store::NewOpaqueUpdate,
        grant: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        lane_sequence: u64,
        logical_sequence: u64,
        logical_kind: facets_crypto::EnvelopeKind,
        issued_at_unix_ms: u64,
    ) -> Result<
        crate::mls::local_publish::PreparedMlsApplicationOutboxMessage,
        crate::runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError,
    > {
        self.mls()
            .author_openmls_application_message_for_grant_at_sequence(
                update,
                grant,
                lane_sequence,
                logical_sequence,
                logical_kind,
                issued_at_unix_ms,
            )
    }
    fn openmls_application_diagnostic_attempt(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        public_epoch: u64,
        loaded_canonical_epoch: u64,
    ) -> Option<crate::mls::application_diagnostics::OpenMlsApplicationDiagnosticAttempt> {
        self.mls().openmls_application_diagnostic_attempt(
            scope_id,
            stream_id,
            public_epoch,
            loaded_canonical_epoch,
        )
    }
    fn product_sync_service_generation_matches(&self, generation: u64) -> bool {
        self.product_sync_service_generation_matches(generation)
    }
    fn ensure_live_sync_generation_current(
        &self,
        generation: u64,
    ) -> Result<(), crate::sync::RuntimeLiveSyncError> {
        self.courier_service()
            .ensure_live_sync_generation_current(generation)
    }
    fn document_lane_reseal_for_claimed_row(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
    ) -> Result<facets_store::SyncOutboxReseal, crate::project_documents::DocumentLaneAuthorshipError>
    {
        self.project_documents()
            .document_lane_reseal_for_claimed_row(claimed)
    }
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::sync::RuntimeSyncStartError> {
        self.ensure_product_service_sync_gates(scope_id, stream_id, accepted_epoch)
    }
}
