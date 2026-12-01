use rand_core::{OsRng, RngCore};
use zeroize::Zeroizing;

use super::wrap_cipher::{unwrap_local_root, wrap_local_root, LOCAL_ROOT_LEN};
use super::{
    compute_vault_lineage_id, LocalRootSecret, ProvisionedVaultWrap, UnwrappedVaultRoot,
    VaultDenialCategory, VaultPortabilityClass, VaultProviderContext, VaultProviderFailure,
    VaultProviderKind, VaultWrapMetadata, VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot,
};

pub struct BackgroundOpenKey(Zeroizing<[u8; LOCAL_ROOT_LEN]>);

impl BackgroundOpenKey {
    pub fn generate() -> Self {
        let mut key = Zeroizing::new([0_u8; LOCAL_ROOT_LEN]);
        OsRng.fill_bytes(key.as_mut());
        Self(key)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VaultProviderFailure> {
        if bytes.len() != LOCAL_ROOT_LEN {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::BackgroundOpenKeyShapeInvalid,
            ));
        }
        let mut key = Zeroizing::new([0_u8; LOCAL_ROOT_LEN]);
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }

    pub fn expose_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }
}

fn background_context(account_subject: &str, device_binding_id: &str) -> VaultProviderContext {
    VaultProviderContext {
        account_subject: account_subject.to_string(),
        device_binding_id: device_binding_id.to_string(),
        provider_kind: VaultProviderKind::BackgroundKey,
        portability_class: VaultPortabilityClass::DeviceBound,
    }
}

pub fn wrap_local_root_for_background_open_key(
    key: &BackgroundOpenKey,
    account_subject: &str,
    device_binding_id: &str,
    vault_id: &str,
    root_generation: u64,
    local_root: &LocalRootSecret,
) -> Result<(WrappedLocalRoot, VaultWrapMetadata), VaultProviderFailure> {
    let metadata = VaultWrapMetadata {
        wrap_id: format!(
            "{vault_id}::{}::generation-{root_generation}",
            VaultProviderKind::BackgroundKey.as_str()
        ),
        vault_id: vault_id.to_string(),
        provider_kind: VaultProviderKind::BackgroundKey,
        portability_class: VaultPortabilityClass::DeviceBound,
        root_generation,
        public_metadata_json: serde_json::json!({
            "vaultId": vault_id,
            "accountSubject": account_subject,
            "deviceBindingId": device_binding_id,
            "lineageId": compute_vault_lineage_id(local_root),
        })
        .to_string(),
    };
    wrap_local_root(
        &background_context(account_subject, device_binding_id),
        key.expose_bytes(),
        local_root,
        &metadata,
    )
    .map(|wrapped| (wrapped, metadata))
}

pub fn unwrap_local_root_with_background_open_key(
    key: &BackgroundOpenKey,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
    account_subject: &str,
    device_binding_id: &str,
) -> Result<LocalRootSecret, VaultProviderFailure> {
    if metadata.provider_kind != VaultProviderKind::BackgroundKey
        || metadata.portability_class != VaultPortabilityClass::DeviceBound
    {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::BackgroundOpenWrapKindInvalid,
        ));
    }
    unwrap_local_root(
        &background_context(account_subject, device_binding_id),
        key.expose_bytes(),
        metadata,
        wrapped_root,
    )
}

pub struct BackgroundOpenVaultProvider {
    key: BackgroundOpenKey,
    account_subject: String,
    device_binding_id: String,
}

impl BackgroundOpenVaultProvider {
    pub fn new(key: BackgroundOpenKey, account_subject: &str, device_binding_id: &str) -> Self {
        Self {
            key,
            account_subject: account_subject.to_string(),
            device_binding_id: device_binding_id.to_string(),
        }
    }
}

impl VaultWrapProvider for BackgroundOpenVaultProvider {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        Ok(background_context(
            &self.account_subject,
            &self.device_binding_id,
        ))
    }

    fn provision_wrap(
        &self,
        _request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::UnavailableProviderProvision,
        ))
    }

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        unwrap_local_root_with_background_open_key(
            &self.key,
            metadata,
            wrapped_root,
            account_subject,
            &self.device_binding_id,
        )
        .map(|local_root| UnwrappedVaultRoot { local_root })
    }
}
