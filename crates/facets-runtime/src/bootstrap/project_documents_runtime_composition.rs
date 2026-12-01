use crate::project_documents::{
    ProjectDocumentCourierHost, ProjectDocumentsRuntimeHost, RuntimeProjectDocuments,
};
use crate::FacetsRuntime;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::DocumentLaneReplayReceipt;
impl ProjectDocumentCourierHost for FacetsRuntime {
    fn dispatch_replayed_project_document_body(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
        body: facets_crypto::ProjectDocumentEpochBody,
        relay_sequence: u64,
        removal_cutoff_replay: bool,
        page_parts: &mut crate::project_documents::DocumentLanePageParts,
    ) -> Result<DocumentLaneReplayReceipt, crate::RuntimeStoreAccessError> {
        let entry = self.courier_dispatch.select_document(body.kind);
        let facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::CourierReceiverEntry::DocumentBody(receive) = &entry.receiver else { unreachable!() };
        receive(
            self,
            authority,
            envelope,
            public_data,
            body,
            relay_sequence,
            removal_cutoff_replay,
            page_parts,
        )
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

    fn ensure_sync_generations_current(
        &self,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), facets_store::StoreError> {
        self.ordered_lane_engine()
            .ensure_sync_generations_current(generation, live_generation)
    }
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
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .bind_persisted_relay_history_generation(transport, scope_id, stream_id)
    }
    fn take_pushed_document_lane_page(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_relay_sequence: u64,
        limit: usize,
    ) -> Option<facets_sync::ReplayResponse> {
        self.courier_service().take_pushed_document_lane_page(
            scope_id,
            stream_id,
            after_relay_sequence,
            limit,
        )
    }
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
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .accept_transport_relay_history_generation(transport, scope_id, stream_id)
    }
    fn request_document_dependency_catchup(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        observed_through_relay_sequence: u64,
    ) {
        self.request_document_dependency_catchup(scope_id, lane_id, observed_through_relay_sequence)
    }
    fn note_document_lane_history_gap(&self, scope_id: &facets_sync::ScopeId) {
        self.sync.record_lane_history_gap(scope_id)
    }
    fn settle_document_dependency_catchup_through_cursor(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        accepted_cursor_sequence: u64,
    ) {
        self.courier_service()
            .settle_document_dependency_catchup_through_cursor(
                scope_id,
                lane_id,
                accepted_cursor_sequence,
            )
    }
    fn document_dependency_absence_confirmed_through(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Option<u64> {
        self.courier_service()
            .document_dependency_absence_confirmed_through(scope_id, lane_id)
    }
}

impl ProjectDocumentsRuntimeHost for FacetsRuntime {
    fn document_sync_authority_from_store(
        &self,
        stored: facets_store::StoredSyncAuthorityState,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        crate::sync_authority_from_store(stored).inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                }
            }
        })
    }

    fn validate_document_sync_keying_epoch_alignment(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), facets_store::StoreError> {
        crate::validate_persisted_sync_keying_epoch_alignment(
            store,
            scope_id,
            stream_id,
            accepted_epoch,
        )
    }

    fn classify_document_lane_admission(
        &self,
        facts: facets_runtime_foundation::DocumentLaneAdmissionFacts,
    ) -> facets_runtime_foundation::DocumentLaneAdmissionPhase {
        crate::sync::product_sync_progress::classify_document_lane_admission(facts)
    }

    fn report_files_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        failure: facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure,
    ) {
        crate::files::report_files_failure(&self.files(), stage, failure)
    }

    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError> {
        self.projected_document_lane_grant_for_sync_path(scope_id, stream_id)
    }

    fn install_join_bundle_domain_entry(
        &self,
        kind: facets_store::JoinBundleEntryStream,
        entry: facets_runtime_foundation::JoinBundleDomainEntry,
    ) -> Result<facets_store::DocumentJoinBundleInstallOutcome, crate::RuntimeStoreAccessError>
    {
        match kind {
            facets_store::JoinBundleEntryStream::Structure => {
                self.spaces().install_join_bundle_structure_entry(entry)
            }
            facets_store::JoinBundleEntryStream::FilesTree => self
                .files()
                .install_join_bundle_files_tree_entry(entry)
                .map_err(crate::files::files_runtime_error_to_store_access),
            facets_store::JoinBundleEntryStream::Document
            | facets_store::JoinBundleEntryStream::Operational => {
                Err(facets_store::StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into())
            }
        }
    }
    fn mark_document_search_stale(&self) {
        self.search().mark_document_search_stale()
    }
    fn local_update_uses_project_document_outer_route(
        &self,
        update: &facets_store::NewOpaqueUpdate,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.mls()
            .local_update_uses_project_document_outer_route(update)
    }
    fn authorize_local_publish_for_grant(
        &self,
        grant: &crate::SpaceSyncGrant,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        self.mls().authorize_local_publish_for_grant(grant)
    }
    fn document_lane_admission_facts(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::spaces::projection_snapshots::DocumentLaneAdmissionFacts,
        crate::RuntimeStoreAccessError,
    > {
        self.spaces().document_lane_admission_facts(space_id)
    }
    fn fetch_embedded_file_previews(
        &self,
        file_ids: &std::collections::BTreeSet<String>,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.files().fetch_embedded_file_previews(file_ids)
    }
}

impl FacetsRuntime {
    pub fn project_documents(&self) -> RuntimeProjectDocuments<'_, Self> {
        RuntimeProjectDocuments::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.document_join_publication_searches,
            self,
        )
    }
}
