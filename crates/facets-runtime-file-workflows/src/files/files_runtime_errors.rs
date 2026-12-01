pub use facets_runtime_foundation::{FilesRuntimeError, RemoteFileMaterializationStage};

use super::FilesAuthorityError;

pub(super) fn files_runtime_error_from_local_space_read(
    error: crate::RuntimeStoreAccessError,
) -> FilesRuntimeError {
    match error {
        crate::RuntimeStoreAccessError::LocalStoreNotOpen { state } => {
            FilesRuntimeError::LocalStoreNotOpen { state }
        }
        crate::RuntimeStoreAccessError::SyncGateFailed { reason, .. } => {
            FilesRuntimeError::Authority(
                facets_runtime_foundation::runtime_foundation::files_contracts::file_authority_error_from_space_grant_reason(reason),
            )
        }
        crate::RuntimeStoreAccessError::Store(store_error) => FilesRuntimeError::Store(store_error),
    }
}

pub fn files_runtime_error_to_store_access(
    error: FilesRuntimeError,
) -> crate::RuntimeStoreAccessError {
    match error {
        FilesRuntimeError::LocalStoreNotOpen { state } => {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { state }
        }
        FilesRuntimeError::Store(error) => crate::RuntimeStoreAccessError::Store(error),
        error => crate::RuntimeStoreAccessError::SyncGateFailed {
            state: crate::runtime_foundation::command_status::LocalRuntimeState::Error,
            reason: error.into(),
        },
    }
}

pub(super) fn files_runtime_error_from_cloud_relay_config_error(
    error: crate::RuntimeCloudRelayConfigError,
    store: &super::FilesStoreHandle,
    context: crate::RuntimeDiagnosticErrorClass,
) -> FilesRuntimeError {
    store.record_failure(
        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
        context,
        error.diagnostic_class(),
    );
    match error {
        crate::RuntimeCloudRelayConfigError::MissingRelayConfig => {
            FilesRuntimeError::RemoteObjectStoreUnavailable(context)
        }
        crate::RuntimeCloudRelayConfigError::RelayConfig(_) => {
            FilesRuntimeError::RemoteObjectStoreUnavailable(context)
        }
        crate::RuntimeCloudRelayConfigError::AccountVerification(error) => {
            FilesRuntimeError::Authority(FilesAuthorityError::RuntimeUnavailable(error.into()))
        }
        crate::RuntimeCloudRelayConfigError::CloudSession(_) => {
            FilesRuntimeError::RemoteObjectStoreUnavailable(context)
        }
    }
}
