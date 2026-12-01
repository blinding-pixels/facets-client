use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn files(&self) -> RuntimeFiles<'_, Self> {
        RuntimeFiles::new(
            self.authority.gate(),
            &self.diagnostics,
            &self.files,
            &self.store,
            self,
        )
    }
}

use crate::cloud_session::RuntimeCloudSessionRequestFence;
use crate::{
    BackgroundDenial, FileAuthorityContext, FilesAuthorityError, RuntimeDiagnosticErrorClass,
    RuntimeStoreAccessError,
};

impl FilesRuntimeHost for FacetsRuntime {
    fn files_member_presentation(&self, store: &mut dyn facets_runtime_foundation::LocalRuntimeStore, binding: &facets_runtime_foundation::RuntimeAccountBinding, member: &facets_store::StoredSpaceMemberAuthorityRecord) -> Result<facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation, facets_store::StoreError>{
        crate::identity::member_presentation::member_presentation(store, binding, member)
    }
    fn files_sync_authority_from_store(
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

    fn files_provider_context_available(&self) -> bool {
        self.security.current_context().is_ok()
    }
    fn files_outbox_claim_owner_id(&self) -> String {
        self.sync.outbox_claim_owner_id().to_string()
    }
    fn current_file_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.runtime_authority()
            .current_file_authority_context(scope_id)
    }
    fn current_file_authority_context_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.runtime_authority()
            .current_file_authority_context_for_space(space_id)
    }
    fn current_file_read_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.runtime_authority()
            .current_file_read_authority_context(scope_id)
    }
    fn file_authority_requester(
        &self,
    ) -> Result<(facets_runtime_foundation::RuntimeAccountBinding, String), FilesAuthorityError>
    {
        self.runtime_authority().current_file_requester()
    }
    fn held_store_file_authority_context(
        &self,
        store: &mut dyn facets_runtime_foundation::LocalRuntimeStore,
        requester: &(facets_runtime_foundation::RuntimeAccountBinding, String),
        scope_id: &facets_sync::ScopeId,
        purpose: facets_runtime_foundation::runtime_authority::FileAuthorityPurpose,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.runtime_authority()
            .file_authority_context_for_scope_in_store(store, requester, scope_id, purpose)
    }

    fn load_local_composed_ydoc_state(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<facets_store::ComposedYdocState, RuntimeStoreAccessError> {
        self.load_local_composed_ydoc_state(space_id, scope_id, stream_id, None)
    }

    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, RuntimeStoreAccessError> {
        self.mls().native_outer_stream_id_for_space(space_id)
    }

    fn record_file_upload_failure(
        &self,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.record_file_upload_failure(error_class, retryable)
    }
    fn clear_cloud_session_if_fence_current(&self, fence: &RuntimeCloudSessionRequestFence) {
        self.cloud_session()
            .clear_cloud_session_if_fence_current(fence)
    }
    fn background_enqueue_linked_file_deleted_notification(
        &self,
        space_id: facets_sync::SpaceId,
        file_id: &str,
        document_id: &str,
        document_title: &str,
        deleted_by: Option<&str>,
    ) -> Result<(), BackgroundDenial> {
        self.background()
            .background_enqueue_linked_file_deleted_notification(
                space_id,
                file_id,
                document_id,
                document_title,
                deleted_by,
            )
    }
}
