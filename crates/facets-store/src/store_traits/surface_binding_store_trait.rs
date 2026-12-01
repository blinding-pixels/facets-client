use crate::{
    NewOpaqueUpdate, NewSyncOutboxItem, StoreError, StoredOpaqueUpdate, StoredSyncOutboxItem,
};
use crate::{NewSurfaceBinding, StoredDeletedSurfaceStream, StoredSurfaceBinding};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SurfaceBindingStore: Send {
    fn upsert_surface_binding(
        &mut self,
        binding: NewSurfaceBinding,
    ) -> Result<StoredSurfaceBinding, StoreError>;

    fn create_surface_binding_and_sync_outbox_item(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>, binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredSurfaceBinding,
            StoredOpaqueUpdate,
            StoredSyncOutboxItem,
        ),
        StoreError,
    >;

    fn upsert_surface_binding_and_append_update(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>, binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<(StoredSurfaceBinding, StoredOpaqueUpdate), StoreError>;

    fn commit_received_mls_surface_binding_announcement(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>, state: crate::ReceivedMlsApplicationState,
        source_project_id: &str,
        binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError>;

    fn delete_surface_binding_stream_and_append_update(
        &mut self,
        space_id: &facets_sync::SpaceId, binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<StoredOpaqueUpdate, StoreError>;

    fn commit_received_mls_surface_binding_deletion(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>, state: crate::ReceivedMlsApplicationState,
        binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError>;

    #[cfg(any(test, feature = "test-support"))]
    fn finalize_surface_binding_deletion_for_test(
        &mut self,
        _binding: NewSurfaceBinding,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }

    fn is_deleted_surface_stream(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<bool, StoreError>;

    fn load_deleted_surface_stream_by_binding_key(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        binding_key: &str,
    ) -> Result<Option<StoredDeletedSurfaceStream>, StoreError>;

    fn load_surface_binding(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError>;

    fn load_pending_removal_surface_binding(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError>;

    fn load_surface_binding_by_stream(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError>;

    fn list_surface_bindings(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        binding_key_prefix: &str,
    ) -> Result<Vec<StoredSurfaceBinding>, StoreError>;

    fn authored_surface_binding_keys(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        binding_key_prefix: &str,
    ) -> Result<std::collections::BTreeSet<String>, StoreError>;
}
}
