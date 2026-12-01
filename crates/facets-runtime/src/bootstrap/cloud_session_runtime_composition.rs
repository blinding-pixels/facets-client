use crate::cloud_session::{CloudSessionRuntimeHost, RuntimeCloudSession};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn cloud_session(&self) -> RuntimeCloudSession<'_, Self> {
        RuntimeCloudSession::new(
            self.authority.gate(),
            &self.cloud_session_authority,
            &self.diagnostics,
            self,
        )
    }
}

impl CloudSessionRuntimeHost for FacetsRuntime {
    fn space_request_signer(&self) -> Option<facets_sync::SharedSpaceRequestSigner> {
        let vault_id = match self.authority.gate().required_account_binding() {
            Ok(binding) => binding.vault_id,
            Err(crate::RuntimeSyncStartError::AccountBindingRequired) => return None,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "cloud-relay-configuration",
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error.diagnostic_class(),
                    false,
                );
                return None;
            }
        };
        Some(std::sync::Arc::new(
            super::space_request_signer_composition::RuntimeSpaceRequestSigner::new(
                std::sync::Arc::clone(&self.authority),
                std::sync::Arc::clone(&self.host_vault_material),
                std::sync::Arc::clone(&self.store),
                vault_id,
                self.diagnostics.runtime_diagnostics_handle(),
            ),
        ))
    }
    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError> {
        crate::runtime_capabilities::RuntimeDeviceAuthorityAccess::current_local_device_id_for_state(
            self,
            account_subject,
            state,
        )
    }
    fn take_lock_renewal_permit(&self) -> bool {
        self.authority.take_lock_renewal_permit()
    }

    fn sync_link_challenge_matches_current_authority(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
    ) -> Result<bool, crate::runtime_foundation::command_status::RuntimeCommandReport> {
        self.account()
            .sync_link_challenge_matches_current_authority(
                facets_account_id,
                device_id,
                account_public_key,
            )
    }

    fn sign_cloud_session_refresh_request(
        &self,
    ) -> Result<crate::RuntimeCloudSessionRefreshProof, crate::RuntimeCloudSessionError> {
        self.account().sign_cloud_session_refresh_request()
    }
}

impl facets_runtime_foundation::RuntimeUnixClockAccess for FacetsRuntime {
    fn now_unix_ms(&self) -> Option<u64> {
        self.unix_clock.now_unix_ms()
    }

    fn handle(
        &self,
    ) -> facets_runtime_foundation::runtime_foundation::runtime_unix_clock::RuntimeUnixClockHandle
    {
        std::sync::Arc::clone(&self.unix_clock)
    }
}
