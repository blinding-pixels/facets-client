use crate::identity::{IdentityRuntimeHost, RuntimeIdentity};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn identity(&self) -> RuntimeIdentity<'_, Self> {
        RuntimeIdentity::new(
            self.authority.gate(),
            &self.store,
            &self.cloud_session_authority,
            &self.identity_assertion_source,
            &self.diagnostics,
            self,
        )
    }
}

impl IdentityRuntimeHost for FacetsRuntime {
    fn locally_authorized_space_grants(
        &self,
    ) -> Result<Vec<crate::SpaceSyncGrant>, crate::RuntimeSyncStartError> {
        crate::runtime_capabilities::RuntimeSpaceAccess::locally_authorized_space_grants(self)
    }
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError> {
        self.sync.configured_relay_http_client(config)
    }
}
