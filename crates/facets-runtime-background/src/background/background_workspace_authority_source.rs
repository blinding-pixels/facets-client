use super::BackgroundRuntimeHost;
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;

pub(super) struct BackgroundWorkspaceAuthority<'a, H: BackgroundRuntimeHost + ?Sized> {
    runtime_state: LocalRuntimeState,
    account_binding: Option<RuntimeAccountBinding>,
    current_device_binding_id: Option<String>,
    host: &'a H,
}

impl<'a, H: BackgroundRuntimeHost + ?Sized> BackgroundWorkspaceAuthority<'a, H> {
    pub(super) fn new(
        runtime_state: LocalRuntimeState,
        account_binding: Option<RuntimeAccountBinding>,
        current_device_binding_id: Option<String>,
        host: &'a H,
    ) -> Self {
        Self {
            runtime_state,
            account_binding,
            current_device_binding_id,
            host,
        }
    }

    pub(super) fn runtime_state(&self) -> LocalRuntimeState {
        self.runtime_state
    }

    pub(super) fn binding_and_device(&self) -> Option<(&RuntimeAccountBinding, &str)> {
        Some((
            self.account_binding.as_ref()?,
            self.current_device_binding_id.as_deref()?,
        ))
    }

    pub(super) fn provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.host.background_provider_context()
    }
    pub(super) fn grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::SecurityFailure,
    > {
        self.host.background_grant_from_stored(grant)
    }
    pub(super) fn validate_grant(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        device_binding_id: &str,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    ) -> Result<(), crate::SyncGateRefusal> {
        self.host
            .held_store_space_authority(
                store,
                binding,
                Some(device_binding_id),
                crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                    scope_id: &grant.scope_id,
                    stream_id: &grant.stream_id,
                },
            )
            .space_authority_grant()
            .map(|_| ())
            .map_err(crate::SyncGateRefusal::from)
    }
}
