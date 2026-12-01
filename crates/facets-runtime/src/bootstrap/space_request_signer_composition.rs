use std::sync::{Arc, Mutex};

use facets_crypto::LocalRootSecret;
use facets_runtime_security_engine::{
    sign_space_member_request, sign_space_member_subscription, SpaceMemberRequestToSign,
    SpaceMemberSubscriptionToSign,
};
use facets_sync::{RelayClientError, SignedSpaceRequest, SpaceMemberRequestSignature};

use crate::runtime_foundation::command_status::LocalRuntimeState;

pub(crate) struct RuntimeSpaceRequestSigner {
    authority: Arc<crate::RuntimeAuthorityCore>,
    host_vault_material: Arc<Mutex<Option<LocalRootSecret>>>,
    store: crate::LocalStoreHandle,
    vault_id: String,
    diagnostics: Option<crate::diagnostics::RuntimeDiagnosticsHandle>,
}

impl RuntimeSpaceRequestSigner {
    pub(crate) fn new(
        authority: Arc<crate::RuntimeAuthorityCore>,
        host_vault_material: Arc<Mutex<Option<LocalRootSecret>>>,
        store: crate::LocalStoreHandle,
        vault_id: String,
        diagnostics: Option<crate::diagnostics::RuntimeDiagnosticsHandle>,
    ) -> Self {
        Self {
            authority,
            host_vault_material,
            store,
            vault_id,
            diagnostics,
        }
    }

    fn signer_local_failure(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> RelayClientError {
        if let Some(sink) = self.diagnostics.as_ref() {
            sink.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "cloud-relay-configuration",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    error_class,
                    retryable,
                ),
            );
        }
        RelayClientError::InvalidConfig
    }

    fn signer_store_failure(
        &self,
        error: impl Into<crate::RuntimeStoreAccessError>,
    ) -> RelayClientError {
        let error = error.into();
        self.signer_local_failure(error.diagnostic_class(), error.diagnostic_retryable())
    }

    fn device_label(&self, space_id: &str) -> Result<String, RelayClientError> {
        let mut store = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                if let Some(diagnostics) = &self.diagnostics {
                    diagnostics.record_runtime_operation_error(error.diagnostic());
                }
                error
            })
            .map_err(|error| self.signer_store_failure(error))?;
        let authority = store
            .load_space_authority_record(&facets_sync::SpaceId::from(space_id))
            .map_err(|error| self.signer_store_failure(error))?
            .ok_or(RelayClientError::InvalidConfig)?;
        let grant = store
            .load_space_grant_record(
                &self.vault_id,
                &authority.sync_scope_id,
                &authority.sync_stream_id,
            )
            .map_err(|error| self.signer_store_failure(error))?
            .ok_or(RelayClientError::InvalidConfig)?;
        Ok(grant.space_device_label)
    }

    fn member_key_generation(&self, space_id: &str) -> Result<u64, RelayClientError> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                if let Some(diagnostics) = &self.diagnostics {
                    diagnostics.record_runtime_operation_error(error.diagnostic());
                }
                error
            })
            .map_err(|error| self.signer_store_failure(error))?
            .load_space_member_key_generation(&self.vault_id, &facets_sync::SpaceId::from(space_id))
            .map_err(|error| self.signer_store_failure(error))?
            .ok_or(RelayClientError::InvalidConfig)
    }

    fn with_local_root<T>(
        &self,
        operation: impl FnOnce(&LocalRootSecret) -> T,
    ) -> Result<T, RelayClientError> {
        if matches!(
            self.authority.state(),
            LocalRuntimeState::Locked | LocalRuntimeState::Error
        ) {
            return Err(RelayClientError::InvalidConfig);
        }
        let guard = match self.host_vault_material.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                drop(poisoned);
                return Err(self.signer_local_failure(
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_HOST_MATERIAL_UNAVAILABLE,
                    false,
                ));
            }
        };
        let root = guard.as_ref().ok_or(RelayClientError::InvalidConfig)?;
        Ok(operation(root))
    }
}

impl facets_sync::SpaceRequestSigner for RuntimeSpaceRequestSigner {
    fn sign_space_request(
        &self,
        space_id: &str,
        device_label: Option<&str>,
        method: &str,
        path_and_query: &str,
        body: &[u8],
    ) -> Result<SignedSpaceRequest, RelayClientError> {
        let device_label = match device_label {
            Some(label) => label.to_string(),
            None => self.device_label(space_id)?,
        };
        let member_key_generation = self.member_key_generation(space_id)?;
        let signed = self.with_local_root(|root| {
            sign_space_member_request(
                root,
                &SpaceMemberRequestToSign {
                    space_id,
                    member_key_generation,
                    device_label: &device_label,
                    method,
                    path_and_query,
                    body,
                },
            )
        })?;
        Ok(SignedSpaceRequest {
            signature: SpaceMemberRequestSignature {
                member_key_id: signed.member_key_id,
                device_label,
                signature: signed.signature,
            },
            member_public_key: signed.member_public_key,
        })
    }

    fn sign_space_subscription(
        &self,
        space_id: &str,
        scope_id: &str,
        stream_id: &str,
    ) -> Result<SpaceMemberRequestSignature, RelayClientError> {
        let device_label = self.device_label(space_id)?;
        let member_key_generation = self.member_key_generation(space_id)?;
        let signed = self.with_local_root(|root| {
            sign_space_member_subscription(
                root,
                &SpaceMemberSubscriptionToSign {
                    space_id,
                    member_key_generation,
                    device_label: &device_label,
                    scope_id,
                    stream_id,
                },
            )
        })?;
        Ok(SpaceMemberRequestSignature {
            member_key_id: signed.member_key_id,
            device_label,
            signature: signed.signature,
        })
    }
}
