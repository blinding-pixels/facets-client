use facets_runtime_foundation::{FilesRuntimeError, SpaceAccessEvent};

pub trait SpaceAccessEventReactionHost {
    fn cleanup_space_access_plaintext(
        &self,
        scope_id: &facets_sync::ScopeId,
        reason: &'static str,
    ) -> Result<(), FilesRuntimeError>;
    fn clear_removed_space_access_selection(&self, space_id: &facets_sync::SpaceId);
    fn forget_space_authority_catchup(&self, scope_id: &facets_sync::ScopeId);
    fn clear_purged_space_access_selection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), facets_runtime_foundation::RuntimeDiagnosticErrorClass>;
}

pub fn react_to_space_access_event(
    host: &(impl SpaceAccessEventReactionHost + ?Sized),
    event: SpaceAccessEvent,
) -> Result<(), facets_runtime_foundation::RuntimeDiagnosticErrorClass> {
    let (space_id, scope_id, reason) = match event {
        SpaceAccessEvent::Closed { space_id, scope_id } => (space_id, scope_id, "space-closed"),
        SpaceAccessEvent::SelfRemoved { space_id, scope_id } => {
            (space_id, scope_id, "membership-self-removed")
        }
        SpaceAccessEvent::Forgetting { scope_id, .. } => {
            return host
                .cleanup_space_access_plaintext(&scope_id, "space-forgotten")
                .map_err(|error| error.legacy_class())
        }
        SpaceAccessEvent::Purged { space_id } => {
            host.forget_space_authority_catchup(&facets_sync::ScopeId::for_space(&space_id));
            return host.clear_purged_space_access_selection(&space_id);
        }
    };
    host.forget_space_authority_catchup(&scope_id);
    let cleanup = host.cleanup_space_access_plaintext(&scope_id, reason);
    host.clear_removed_space_access_selection(&space_id);
    cleanup.map_err(|error| error.legacy_class())?;
    Ok(())
}
