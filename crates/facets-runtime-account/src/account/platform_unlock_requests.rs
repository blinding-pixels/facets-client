use crate::runtime_foundation::command_status::RuntimeCommandReport;
use facets_crypto::{PlatformUnlockChallenge, PlatformUnlockPeer, VaultProviderKind};

pub use facets_runtime_foundation::runtime_foundation::account_contracts::{
    RuntimePlatformUnlockKeyCreateRequest, RuntimePlatformUnlockKeyPort,
    RuntimePlatformUnlockProofRequest, RuntimePlatformUnlockPurpose,
    RuntimePlatformUnlockUnwrapRequest,
};

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn account_unavailable(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> RuntimeCommandReport {
        RuntimeCommandReport::unavailable(self.authority.state(), reason)
    }

    pub fn platform_unlock_unwrap_request(
        &self,
    ) -> Result<RuntimePlatformUnlockUnwrapRequest, RuntimeCommandReport> {
        Ok(RuntimePlatformUnlockUnwrapRequest::for_wrap_peer(
            self.current_platform_unlock_wrap_peer()?,
            self.authority.lock_fence(),
        ))
    }

    pub fn platform_unlock_proof_request(
        &self,
        purpose: RuntimePlatformUnlockPurpose,
    ) -> Result<RuntimePlatformUnlockProofRequest, RuntimeCommandReport> {
        let peer = self.current_platform_unlock_wrap_peer()?;
        let challenge = if peer.android_envelope().is_some() {
            PlatformUnlockChallenge::issue_android(
                peer.key_id().to_string(),
                peer.peer_public_key().clone(),
            )
        } else {
            PlatformUnlockChallenge::issue(peer.key_id().to_string())
        }
        .map_err(|failure| self.platform_unlock_failure_report(failure))?;
        Ok(RuntimePlatformUnlockProofRequest::for_challenge(
            purpose, challenge,
        ))
    }

    fn current_platform_unlock_wrap_peer(
        &self,
    ) -> Result<PlatformUnlockPeer, RuntimeCommandReport> {
        let manifest = self
            .stable_bootstrap_manifest_for_unlock_routing()
            .map_err(|error: crate::RuntimeStoreAccessError| {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    {
                        if let Some(cause) = error.local_cause_class() {
                            self.diagnostics.record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                cause,
                                false,
                            );
                        }
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                &error,
                            );
                            error.diagnostic_class()
                        }
                    },
                    false,
                );
                self.account_unavailable(error.public_class())
            })?
            .filter(|manifest| !manifest.revoked)
            .ok_or_else(|| {
                self.account_unavailable(
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                )
            })?;
        let wrap = manifest
            .wraps
            .iter()
            .filter(|wrap| wrap.provider_kind == VaultProviderKind::LocalDevice)
            .max_by_key(|wrap| wrap.root_generation)
            .ok_or_else(|| {
                self.account_unavailable(
                    crate::RuntimeDiagnosticErrorClass::PORTABLE_RECOVERY_REQUIRED,
                )
            })?;
        PlatformUnlockPeer::for_wrap(&facets_crypto::VaultWrapMetadata {
            vault_id: wrap.vault_id.clone(),
            wrap_id: wrap.wrap_id.clone(),
            provider_kind: wrap.provider_kind,
            portability_class: wrap.portability_class,
            root_generation: wrap.root_generation,
            public_metadata_json: wrap.public_metadata_json.clone(),
        })
        .map_err(|failure| self.platform_unlock_failure_report(failure))
    }

    pub fn platform_unlock_key_create_request(
        &self,
    ) -> Result<RuntimePlatformUnlockKeyCreateRequest, RuntimeCommandReport> {
        self.query_account_bootstrap()
            .map_err(|error: crate::RuntimeStoreAccessError| {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    {
                        if let Some(cause) = error.local_cause_class() {
                            self.diagnostics.record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                cause,
                                false,
                            );
                        }
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                &error,
                            );
                            error.diagnostic_class()
                        }
                    },
                    false,
                );
                self.account_unavailable(error.public_class())
            })?
            .ok_or_else(|| {
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::NOACCOUNTFORUNLOCKKEY)
            })?;
        Ok(RuntimePlatformUnlockKeyCreateRequest::for_new_key(
            new_platform_unlock_key_id(),
            None,
            self.authority.lock_fence(),
        ))
    }

    pub fn recovery_platform_unlock_key_create_request(
        &self,
    ) -> Result<RuntimePlatformUnlockKeyCreateRequest, RuntimeCommandReport> {
        let routing = self
            .prepare_recovery_unlock_key()
            .map_err(|reason| self.account_unavailable(reason))?;
        Ok(RuntimePlatformUnlockKeyCreateRequest::for_new_key(
            new_platform_unlock_key_id(),
            Some(routing),
            self.authority.lock_fence(),
        ))
    }
}

fn new_platform_unlock_key_id() -> String {
    format!("unlock-key-{}", uuid::Uuid::new_v4())
}
