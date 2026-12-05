use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_sync::relay::transport::account_recovery::AccountRecoveryWrapUploadRequest;

use crate::RuntimeAccountRecoveryFailure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeAccountRecoveryWrapUploadStatus {
    Uploaded,
    Retryable,
    FailedClosed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeAccountRecoveryWrapUploadReport {
    pub status: RuntimeAccountRecoveryWrapUploadStatus,
    pub reason: Option<&'static str>,
}

impl RuntimeAccountRecoveryWrapUploadReport {
    fn uploaded() -> Self {
        Self {
            status: RuntimeAccountRecoveryWrapUploadStatus::Uploaded,
            reason: None,
        }
    }

    fn denied(reason: &'static str, retryable: bool) -> Self {
        Self {
            status: if retryable {
                RuntimeAccountRecoveryWrapUploadStatus::Retryable
            } else {
                RuntimeAccountRecoveryWrapUploadStatus::FailedClosed
            },
            reason: Some(reason),
        }
    }

    pub fn retryable(&self) -> bool {
        self.status == RuntimeAccountRecoveryWrapUploadStatus::Retryable
    }
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub async fn upload_account_recovery_wrap_against_configured_relay(
        &self,
    ) -> RuntimeAccountRecoveryWrapUploadReport {
        let manifest = match self.read_stable_bootstrap_manifest() {
            Ok(Some(manifest)) => manifest,
            Ok(None) => {
                let error = RuntimeAccountRecoveryFailure::WrapMissing;
                return self.account_recovery_wrap_upload_denied(
                    error.diagnostic_class(),
                    error.retryable(),
                );
            }
            Err(error) => {
                let error = RuntimeAccountRecoveryFailure::Store(error.diagnostic_class());
                return self.account_recovery_wrap_upload_denied(
                    error.diagnostic_class(),
                    error.retryable(),
                );
            }
        };
        let account_subject = manifest.account_subject.clone();
        let request = match account_recovery_wrap_upload_request(manifest) {
            Ok(request) => request,
            Err(error) => {
                return self.account_recovery_wrap_upload_denied(
                    error.diagnostic_class(),
                    error.retryable(),
                );
            }
        };
        let configured = match self.host.configured_cloud_relay_config_with_fence().await {
            Ok(configured) => configured,
            Err(error) => {
                let failure = RuntimeAccountRecoveryFailure::Cloud(error.diagnostic_class());
                return self.account_recovery_wrap_upload_denied(
                    failure.diagnostic_class(),
                    failure.retryable(),
                );
            }
        };
        let fence = configured.cloud_session_fence.clone();
        let client = match self
            .host
            .configured_relay_http_client(configured.relay_config)
        {
            Ok(client) => client,
            Err(error) => {
                let failure = RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                    self.diagnostics,
                    &error,
                );
                return self.account_recovery_wrap_upload_denied(
                    failure.diagnostic_class(),
                    failure.retryable(),
                );
            }
        };
        if let Err(error) = client
            .upload_account_recovery_wrap_async(&account_subject, &request)
            .await
        {
            let failure = RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                self.diagnostics,
                &error,
            );
            return self.account_recovery_wrap_upload_denied(
                failure.diagnostic_class(),
                failure.retryable(),
            );
        }
        if self
            .host
            .ensure_cloud_session_request_fence_current(&fence)
            .is_err()
        {
            return self.account_recovery_wrap_upload_denied(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_CLOUD_SESSION_STALE,
                true,
            );
        }
        RuntimeAccountRecoveryWrapUploadReport::uploaded()
    }

    pub(super) fn account_recovery_wrap_upload_key(&self) -> Option<(String, String)> {
        let manifest = match self.read_stable_bootstrap_manifest() {
            Ok(Some(manifest)) => manifest,
            Ok(None) => return None,
            Err(error) => {
                let error = RuntimeAccountRecoveryFailure::Store(error.diagnostic_class());
                self.account_recovery_wrap_upload_denied(
                    error.diagnostic_class(),
                    error.retryable(),
                );
                return None;
            }
        };
        let account = manifest.account_subject.clone();
        match account_recovery_wrap_upload_request(manifest) {
            Ok(request) => Some((
                account,
                format!("{}:{}", request.client_mutation_id, request.root_generation),
            )),
            Err(error) => {
                self.account_recovery_wrap_upload_denied(
                    error.diagnostic_class(),
                    error.retryable(),
                );
                None
            }
        }
    }

    fn account_recovery_wrap_upload_denied(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> RuntimeAccountRecoveryWrapUploadReport {
        self.diagnostics.record_runtime_local_failure(
            "account-recovery",
            crate::RuntimeDiagnosticStage::WRAP_UPLOAD,
            reason,
            retryable,
        );
        RuntimeAccountRecoveryWrapUploadReport::denied(reason.as_str(), retryable)
    }
}

fn account_recovery_wrap_upload_request(
    manifest: facets_store::StoredVaultBootstrapManifest,
) -> Result<AccountRecoveryWrapUploadRequest, RuntimeAccountRecoveryFailure> {
    if manifest.revoked
        || manifest.lifecycle != facets_store::VaultBootstrapLifecycle::Onboarded
        || manifest.account_subject.trim().is_empty()
    {
        return Err(RuntimeAccountRecoveryFailure::AuthorityInvalid);
    }
    let mut recovery_wraps = manifest
        .wraps
        .into_iter()
        .filter(|wrap| wrap.provider_kind == facets_crypto::VaultProviderKind::Recovery);
    let wrap = recovery_wraps
        .next()
        .ok_or(RuntimeAccountRecoveryFailure::WrapMissing)?;
    if recovery_wraps.next().is_some()
        || wrap.portability_class != facets_crypto::VaultPortabilityClass::Portable
        || wrap.vault_id != manifest.vault_id
    {
        return Err(RuntimeAccountRecoveryFailure::AuthorityInvalid);
    }
    let binding = wrap
        .recovery_root_binding_mac
        .as_ref()
        .filter(|binding| binding.len() == facets_crypto::RECOVERY_ROOT_BINDING_MAC_LEN)
        .ok_or(RuntimeAccountRecoveryFailure::AuthorityInvalid)?;
    let client_mutation_id = format!(
        "account-recovery-wrap:v1:{}",
        facets_crypto::account_recovery_wrap_client_mutation_id_sha256_hex(
            &manifest.account_subject,
            &wrap.wrap_id,
        )
    );
    Ok(AccountRecoveryWrapUploadRequest {
        client_mutation_id,
        vault_id: wrap.vault_id,
        wrap_id: wrap.wrap_id,
        root_generation: wrap.root_generation,
        wrapped_root_base64: STANDARD.encode(wrap.wrapped_root.expose_bytes()),
        recovery_root_binding_mac_base64: STANDARD.encode(binding),
        public_metadata_json: wrap.public_metadata_json,
    })
}
