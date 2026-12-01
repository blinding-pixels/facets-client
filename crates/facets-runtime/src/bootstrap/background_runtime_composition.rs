use crate::background::{BackgroundRuntimeHost, RuntimeBackground};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn background(&self) -> RuntimeBackground<'_, Self> {
        RuntimeBackground::new(
            self.authority.gate(),
            &self.background_kernel,
            &self.diagnostics,
            self,
        )
    }
}

impl BackgroundRuntimeHost for FacetsRuntime {
    fn background_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.security.current_context()
    }
    fn background_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::SecurityFailure,
    > {
        facets_runtime_security_engine::runtime_grant_from_stored(grant)
    }

    fn install_pending_notification_withdrawal(
        &self,
        withdraw: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) {
        self.authority.install_notification_withdrawal(withdraw);
    }
}
