use crate::{
    BackgroundDenial, FileAuthorityContext, FilesAuthorityError, RuntimeDiagnosticErrorClass,
    RuntimeStoreAccessError,
};
use facets_runtime_foundation::RuntimeCloudSessionRequestFence;

pub trait FilesRuntimeHost:
    Sync
    + crate::runtime_capabilities::RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeRemoteAccountAuthority
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeRelayAccess
    + crate::runtime_capabilities::RuntimeHostHandoff
    + crate::runtime_capabilities::RuntimeFileCloudSessionFence
    + crate::runtime_capabilities::RuntimeDeviceAuthorityAccess
    + crate::runtime_capabilities::RuntimeLocalOpaquePublicationAccess
    + crate::runtime_capabilities::RuntimeDerivedStreamAccess
{
    fn files_member_presentation(&self, store: &mut dyn facets_runtime_foundation::LocalRuntimeStore, binding: &facets_runtime_foundation::RuntimeAccountBinding, member: &facets_store::StoredSpaceMemberAuthorityRecord) -> Result<facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation, facets_store::StoreError>;
    fn files_sync_authority_from_store(
        &self,
        stored: facets_store::StoredSyncAuthorityState,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;
    fn files_provider_context_available(&self) -> bool;
    fn files_outbox_claim_owner_id(&self) -> String;
    fn current_file_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError>;
    fn current_file_authority_context_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError>;
    fn current_file_read_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError>;
    fn file_authority_requester(
        &self,
    ) -> Result<(facets_runtime_foundation::RuntimeAccountBinding, String), FilesAuthorityError>;
    fn held_store_file_authority_context(
        &self,
        store: &mut dyn facets_runtime_foundation::LocalRuntimeStore,
        requester: &(facets_runtime_foundation::RuntimeAccountBinding, String),
        scope_id: &facets_sync::ScopeId,
        purpose: facets_runtime_foundation::runtime_authority::FileAuthorityPurpose,
    ) -> Result<FileAuthorityContext, FilesAuthorityError>;
    fn load_local_composed_ydoc_state(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<facets_store::ComposedYdocState, RuntimeStoreAccessError>;
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, RuntimeStoreAccessError>;
    fn record_file_upload_failure(&self, error_class: RuntimeDiagnosticErrorClass, retryable: bool);
    fn clear_cloud_session_if_fence_current(&self, fence: &RuntimeCloudSessionRequestFence);
    fn background_enqueue_linked_file_deleted_notification(
        &self,
        space_id: facets_sync::SpaceId,
        file_id: &str,
        document_id: &str,
        document_title: &str,
        deleted_by: Option<&str>,
    ) -> Result<(), BackgroundDenial>;
}
