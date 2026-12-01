use super::{status::map_provider_failure, SecurityEngine, SecurityFailure};
use facets_crypto::{VaultPortabilityClass, VaultProviderContext, VaultWrapMetadata};
use facets_store::{
    RootWrapPublicMetadata, StoredVaultAccountBinding, StoredVaultBootstrapManifest,
    StoredVaultBootstrapManifestState, StoredVaultDeviceBinding, StoredVaultMetadata,
};

impl SecurityEngine {
    pub fn current_context(&self) -> Result<VaultProviderContext, SecurityFailure> {
        self.provider
            .current_context()
            .map_err(|error| map_provider_failure(self, error))
    }

    pub fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), SecurityFailure> {
        self.provider
            .set_bootstrap_context(account_subject, device_binding_id)
            .map_err(|error| map_provider_failure(self, error))
    }
}

pub(super) fn validate_provisioned_wrap(
    metadata: &VaultWrapMetadata,
    context: &VaultProviderContext,
) -> Result<(), SecurityFailure> {
    if metadata.provider_kind != context.provider_kind {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ProvisionedWrapProviderMismatch,
        ));
    }
    if metadata.portability_class != context.portability_class {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ProvisionedWrapPortabilityMismatch,
        ));
    }

    let public_metadata = RootWrapPublicMetadata::from_json(&metadata.public_metadata_json)
        .map_err(|error| {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::ProvisionedWrapMetadataInvalid,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    false,
                ),
            )
            .with_store_error_cause(error.clone())
        })?;
    if public_metadata.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ProvisionedWrapVaultMismatch,
        ));
    }
    if public_metadata.account_subject != context.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ProvisionedWrapAccountMismatch,
        ));
    }
    if metadata.portability_class == VaultPortabilityClass::DeviceBound
        && public_metadata.device_binding_id != context.device_binding_id
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ProvisionedWrapDeviceMismatch,
        ));
    }

    Ok(())
}

pub(super) fn validate_wrap_metadata_binding(
    metadata: &VaultWrapMetadata,
    context: &VaultProviderContext,
    account_subject: &str,
    allow_portable_device_mismatch: bool,
) -> Result<(), SecurityFailure> {
    if metadata.provider_kind != context.provider_kind {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::WrapBindingProviderMismatch,
        ));
    }
    if metadata.portability_class != context.portability_class {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::WrapBindingPortabilityMismatch,
        ));
    }
    let public_metadata = RootWrapPublicMetadata::from_json(&metadata.public_metadata_json)
        .map_err(|error| {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::WrapBindingMetadataInvalid,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    false,
                ),
            )
            .with_store_error_cause(error.clone())
        })?;
    if public_metadata.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::WrapBindingVaultMismatch,
        ));
    }
    if public_metadata.account_subject != account_subject
        || public_metadata.account_subject != context.account_subject
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::AccountMismatch,
        ));
    }
    if (!allow_portable_device_mismatch
        || metadata.portability_class == VaultPortabilityClass::DeviceBound)
        && public_metadata.device_binding_id != context.device_binding_id
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::DeviceMismatch,
        ));
    }

    Ok(())
}

pub(super) fn has_portable_recovery_wrap(
    metadata: &[VaultWrapMetadata],
    context: &VaultProviderContext,
) -> bool {
    metadata.iter().any(|wrap| {
        wrap.provider_kind == context.provider_kind
            && wrap.portability_class == VaultPortabilityClass::Portable
    })
}

pub(super) fn validate_bootstrap_metadata_binding(
    metadata: &VaultWrapMetadata,
    bootstrap_manifest: &StoredVaultBootstrapManifest,
    account_subject: &str,
) -> Result<(), SecurityFailure> {
    let public_metadata = RootWrapPublicMetadata::from_json(&metadata.public_metadata_json)
        .map_err(|error| {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::BootstrapWrapMetadataInvalid,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    false,
                ),
            )
            .with_store_error_cause(error.clone())
        })?;
    if public_metadata.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapMetadataVaultMismatch,
        ));
    }
    if bootstrap_manifest.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapManifestVaultMismatch,
        ));
    }
    if bootstrap_manifest.account_subject != account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapAccountMismatch,
        ));
    }
    if bootstrap_manifest.account_subject != public_metadata.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapMetadataAccountMismatch,
        ));
    }
    if metadata.portability_class == VaultPortabilityClass::DeviceBound
        && public_metadata.device_binding_id != bootstrap_manifest.device_binding_id
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapDeviceMismatch,
        ));
    }
    if bootstrap_manifest.lineage_id != public_metadata.lineage_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapLineageMismatch,
        ));
    }
    if !manifest_contains_wrap(bootstrap_manifest, metadata) {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::BootstrapWrapManifestEntryMissing,
        ));
    }
    Ok(())
}

pub(super) fn validate_recovery_bootstrap_metadata_binding(
    metadata: &VaultWrapMetadata,
    bootstrap_manifest: &StoredVaultBootstrapManifest,
    account_subject: &str,
) -> Result<(), SecurityFailure> {
    let public_metadata = RootWrapPublicMetadata::from_json(&metadata.public_metadata_json)
        .map_err(|error| {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::RecoveryBootstrapWrapMetadataInvalid,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    false,
                ),
            )
            .with_store_error_cause(error.clone())
        })?;
    if metadata.provider_kind != facets_crypto::VaultProviderKind::Recovery {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapProviderMismatch,
        ));
    }
    if metadata.portability_class != VaultPortabilityClass::Portable {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapPortabilityMismatch,
        ));
    }
    if public_metadata.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapMetadataVaultMismatch,
        ));
    }
    if bootstrap_manifest.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapManifestVaultMismatch,
        ));
    }
    if bootstrap_manifest.account_subject != account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapAccountMismatch,
        ));
    }
    if bootstrap_manifest.account_subject != public_metadata.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapMetadataAccountMismatch,
        ));
    }
    if bootstrap_manifest.lineage_id != public_metadata.lineage_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapLineageMismatch,
        ));
    }
    if !manifest_contains_wrap(bootstrap_manifest, metadata) {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryBootstrapWrapManifestEntryMissing,
        ));
    }
    Ok(())
}

pub(super) fn validate_device_bootstrap_binding(
    device_binding: &StoredVaultDeviceBinding,
    bootstrap_manifest: &StoredVaultBootstrapManifest,
) -> Result<(), SecurityFailure> {
    if device_binding.vault_id != bootstrap_manifest.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::DeviceBootstrapVaultMismatch,
        ));
    }
    if device_binding.device_binding_id != bootstrap_manifest.device_binding_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::DeviceBootstrapDeviceMismatch,
        ));
    }
    if !bootstrap_manifest.wraps.iter().any(|wrap| {
        wrap.provider_kind == device_binding.provider_kind
            && wrap.portability_class == device_binding.portability_class
    }) {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::DeviceBootstrapWrapMissing,
        ));
    }

    Ok(())
}

fn manifest_contains_wrap(
    manifest: &StoredVaultBootstrapManifest,
    metadata: &VaultWrapMetadata,
) -> bool {
    manifest.wraps.iter().any(|wrap| {
        wrap.wrap_id == metadata.wrap_id
            && wrap.provider_kind == metadata.provider_kind
            && wrap.portability_class == metadata.portability_class
            && wrap.root_generation == metadata.root_generation
    })
}

pub(super) fn validate_main_store_bootstrap_binding(
    manifest: &StoredVaultBootstrapManifest,
    metadata: &StoredVaultMetadata,
    account_binding: &StoredVaultAccountBinding,
    device_binding: &StoredVaultDeviceBinding,
    manifest_state: &StoredVaultBootstrapManifestState,
) -> Result<(), SecurityFailure> {
    if manifest.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapMetadataVaultMismatch,
        ));
    }
    if manifest.vault_id != account_binding.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapAccountVaultMismatch,
        ));
    }
    if manifest.vault_id != device_binding.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapDeviceVaultMismatch,
        ));
    }
    if manifest.vault_id != manifest_state.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapStateVaultMismatch,
        ));
    }
    if manifest.account_subject != account_binding.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapAccountMismatch,
        ));
    }
    if manifest.device_binding_id != device_binding.device_binding_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapDeviceMismatch,
        ));
    }
    if manifest.generation != manifest_state.manifest_generation {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapGenerationMismatch,
        ));
    }
    if manifest.lineage_id != manifest_state.lineage_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::MainStoreBootstrapLineageMismatch,
        ));
    }
    validate_device_bootstrap_binding(device_binding, manifest)
}

pub(super) fn validate_transferred_main_store_binding(
    manifest: &StoredVaultBootstrapManifest,
    metadata: &StoredVaultMetadata,
    account_binding: &StoredVaultAccountBinding,
    device_binding: &StoredVaultDeviceBinding,
    manifest_state: &StoredVaultBootstrapManifestState,
) -> Result<(), SecurityFailure> {
    if manifest.vault_id != metadata.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapMetadataVaultMismatch,
        ));
    }
    if manifest.vault_id != account_binding.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapAccountVaultMismatch,
        ));
    }
    if manifest.vault_id != device_binding.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapDeviceVaultMismatch,
        ));
    }
    if manifest.vault_id != manifest_state.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapStateVaultMismatch,
        ));
    }
    if manifest.account_subject != account_binding.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapAccountMismatch,
        ));
    }
    if manifest.lineage_id != manifest_state.lineage_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::TransferredMainStoreBootstrapLineageMismatch,
        ));
    }
    Ok(())
}
