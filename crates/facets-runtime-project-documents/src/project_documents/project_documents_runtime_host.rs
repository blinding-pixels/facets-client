use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::DocumentLaneReplayReceipt;
pub trait ProjectDocumentCourierHost {
    fn dispatch_replayed_project_document_body(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
        body: facets_crypto::ProjectDocumentEpochBody,
        relay_sequence: u64,
        removal_cutoff_replay: bool,
        page_parts: &mut crate::project_documents::DocumentLanePageParts,
    ) -> Result<DocumentLaneReplayReceipt, crate::RuntimeStoreAccessError>;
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
    fn ensure_sync_generations_current(
        &self,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), facets_store::StoreError>;
    fn bind_persisted_relay_history_generation<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<String>,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn take_pushed_document_lane_page(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_relay_sequence: u64,
        limit: usize,
    ) -> Option<facets_sync::ReplayResponse>;
    fn accept_transport_relay_history_generation<T>(
        &self,
        transport: &T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<String>,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn request_document_dependency_catchup(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        observed_through_relay_sequence: u64,
    );
    fn note_document_lane_history_gap(&self, scope_id: &facets_sync::ScopeId);
    fn settle_document_dependency_catchup_through_cursor(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        accepted_cursor_sequence: u64,
    );
    fn document_dependency_absence_confirmed_through(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Option<u64>;
}

pub trait ProjectDocumentsRuntimeHost:
    crate::runtime_capabilities::RuntimeReplayDiagnosticsAccess
    + facets_runtime_foundation::RuntimeUnixClockAccess
    + crate::runtime_capabilities::RuntimeYdocMaintenanceAccess
    + Sync
    + ProjectDocumentCourierHost
    + facets_runtime_foundation::RuntimeSpaceAccess
    + facets_runtime_foundation::RuntimeDeviceAuthorityAccess
    + crate::runtime_capabilities::RuntimeRemoteChangePresentation
{
    fn document_sync_authority_from_store(
        &self,
        stored: facets_store::StoredSyncAuthorityState,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;
    fn validate_document_sync_keying_epoch_alignment(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), facets_store::StoreError>;
    fn classify_document_lane_admission(
        &self,
        facts: facets_runtime_foundation::DocumentLaneAdmissionFacts,
    ) -> facets_runtime_foundation::DocumentLaneAdmissionPhase;
    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError>;
    fn install_join_bundle_domain_entry(
        &self,
        kind: facets_store::JoinBundleEntryStream,
        entry: facets_runtime_foundation::JoinBundleDomainEntry,
    ) -> Result<facets_store::DocumentJoinBundleInstallOutcome, crate::RuntimeStoreAccessError>;
    fn mark_document_search_stale(&self);
    fn local_update_uses_project_document_outer_route(
        &self,
        update: &facets_store::NewOpaqueUpdate,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn authorize_local_publish_for_grant(
        &self,
        grant: &crate::SpaceSyncGrant,
    ) -> Result<(), crate::RuntimeStoreAccessError>;
    fn document_lane_admission_facts(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<facets_runtime_foundation::DocumentLaneAdmissionFacts, crate::RuntimeStoreAccessError>;
    fn report_files_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        failure: facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure,
    );
    fn fetch_embedded_file_previews(
        &self,
        file_ids: &std::collections::BTreeSet<String>,
    ) -> Result<(), crate::FilesRuntimeError>;
}
