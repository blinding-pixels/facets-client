use facets_crypto::LocalRootSecret;

pub struct HostVaultMaterial {
    local_root: LocalRootSecret,
}

impl HostVaultMaterial {
    pub fn from_security_unlock(local_root: LocalRootSecret) -> Self {
        Self { local_root }
    }

    pub fn into_unlocked_local_root(self) -> LocalRootSecret {
        self.local_root
    }
}

use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostLocalRootReason {
    LocalUnlockRequired,
    HostMaterialUnavailable,
}

impl HostLocalRootReason {
    pub fn as_str(self) -> &'static str {
        self.diagnostic_class().as_str()
    }

    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalUnlockRequired => crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            Self::HostMaterialUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_HOST_MATERIAL_UNAVAILABLE
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostLocalRootUnavailable {
    pub state: LocalRuntimeState,
    pub reason: HostLocalRootReason,
}

impl From<HostLocalRootUnavailable> for RuntimeCommandReport {
    fn from(error: HostLocalRootUnavailable) -> Self {
        RuntimeCommandReport::unavailable(error.state, error.reason.diagnostic_class())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeMaterialHandle {
    pub material_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub epoch: u64,
}

impl std::fmt::Debug for RuntimeMaterialHandle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeMaterialHandle")
            .field("material_id", &"redacted")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .finish()
    }
}

use facets_crypto::OpenMlsDeviceSigningKeyPair;
pub struct LocalCertifiedDeviceAuthority {
    mls_leaf_signing_public_key: Vec<u8>,
    mls_leaf_signer: OpenMlsDeviceSigningKeyPair,
    device_identity_signer: OpenMlsDeviceSigningKeyPair,
    authority_generation: u64,
    device_identity_certificate_bytes: Vec<u8>,
    mls_leaf_certificate_bytes: Vec<u8>,
}

impl LocalCertifiedDeviceAuthority {
    pub fn from_verified_device_authority_material(
        mls_leaf_signing_public_key: Vec<u8>,
        mls_leaf_signer: OpenMlsDeviceSigningKeyPair,
        device_identity_signer: OpenMlsDeviceSigningKeyPair,
        authority_generation: u64,
        device_identity_certificate_bytes: Vec<u8>,
        mls_leaf_certificate_bytes: Vec<u8>,
    ) -> Self {
        Self {
            mls_leaf_signing_public_key,
            mls_leaf_signer,
            device_identity_signer,
            authority_generation,
            device_identity_certificate_bytes,
            mls_leaf_certificate_bytes,
        }
    }
    pub fn into_certified_device_authority_parts(
        self,
    ) -> (
        Vec<u8>,
        OpenMlsDeviceSigningKeyPair,
        OpenMlsDeviceSigningKeyPair,
        u64,
        Vec<u8>,
        Vec<u8>,
    ) {
        (
            self.mls_leaf_signing_public_key,
            self.mls_leaf_signer,
            self.device_identity_signer,
            self.authority_generation,
            self.device_identity_certificate_bytes,
            self.mls_leaf_certificate_bytes,
        )
    }
}

pub struct LocalBackupSigningAuthority {
    signer: OpenMlsDeviceSigningKeyPair,
    authority_generation: u64,
    account_binding_public_key: Vec<u8>,
    device_identity_certificate_bytes: Vec<u8>,
}

impl LocalBackupSigningAuthority {
    pub fn from_backup_signing_authority(
        signer: OpenMlsDeviceSigningKeyPair,
        authority_generation: u64,
        account_binding_public_key: Vec<u8>,
        device_identity_certificate_bytes: Vec<u8>,
    ) -> Self {
        Self {
            signer,
            authority_generation,
            account_binding_public_key,
            device_identity_certificate_bytes,
        }
    }
    pub fn account_binding_public_key(&self) -> &[u8] {
        &self.account_binding_public_key
    }
    pub fn into_backup_signing_parts(self) -> (Vec<u8>, Vec<u8>, u64, OpenMlsDeviceSigningKeyPair) {
        (
            self.device_identity_certificate_bytes,
            self.account_binding_public_key,
            self.authority_generation,
            self.signer,
        )
    }
}
