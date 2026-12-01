use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SelectedSpaceGrantAuthority;
use crate::runtime_foundation::space_grant_contracts::SpaceGrantAuthorityError;
use crate::runtime_foundation::space_grant_contracts::{LocalSpaceReadGrant, SpaceSyncGrant};
use crate::RuntimeStoreAccessError;

pub trait RuntimeSpaceAuthorityGuard {
    fn held_store_space_authority(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        device_binding_id: Option<&str>,
        action: crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction<'_>,
    ) -> crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAnswer;
    fn ensure_stream_authority_by_authority(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        check: crate::StreamAuthorityCheck,
    ) -> Result<(), crate::StreamAuthorityRefusal>;
}

pub trait RuntimeSpaceAccess: RuntimeSpaceAuthorityGuard {
    fn authorized_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<crate::SpaceSyncGrant, crate::RuntimeStoreAccessError>;
    fn persisted_active_space_grants(
        &self,
    ) -> Result<Vec<SpaceSyncGrant>, crate::RuntimeSyncStartError>;

    fn locally_authorized_space_grants(
        &self,
    ) -> Result<Vec<SpaceSyncGrant>, crate::RuntimeSyncStartError>;
    fn readable_space_ids(
        &self,
    ) -> Result<std::collections::BTreeSet<facets_sync::SpaceId>, RuntimeStoreAccessError>;
    fn ensure_local_store_open(&self) -> Result<(), RuntimeStoreAccessError>;
    fn sync_egress_stopped(&self) -> bool;

    fn current_space_grant(
        &self,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    >;

    fn selected_space_grant_authority(
        &self,
    ) -> Result<SelectedSpaceGrantAuthority, RuntimeStoreAccessError>;

    fn selected_space_grant_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        authority: SelectedSpaceGrantAuthority,
        state: LocalRuntimeState,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    >;

    fn persisted_active_space_grant_for_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError>;

    fn space_grant_authority_context(
        &self,
    ) -> Result<(RuntimeAccountBinding, String), SpaceGrantAuthorityError>;

    fn current_local_surface_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    >;

    fn current_local_space_read_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<LocalSpaceReadGrant, RuntimeStoreAccessError>;

    fn authorize_local_binding_scope(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), RuntimeStoreAccessError>;

    fn authorize_local_opaque_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError>;

    fn authorize_local_ydoc_stream_read(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError>;

    fn local_space_read_grant_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        space_id: &facets_sync::SpaceId,
        state: LocalRuntimeState,
    ) -> Result<LocalSpaceReadGrant, RuntimeStoreAccessError>;
}
