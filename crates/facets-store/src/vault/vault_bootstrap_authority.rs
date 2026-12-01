use crate::{NewVaultRootWrap, StoreError, StoredVaultRootWrap};

pub(crate) const VAULT_BOOTSTRAP_SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultBootstrapLifecycle {
    Uninitialized,
    Onboarding,
    RecoveryPending,
    TransferPending,
    Onboarded,
}

impl VaultBootstrapLifecycle {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "uninitialized",
            Self::Onboarding => "onboarding",
            Self::RecoveryPending => "recovery-pending",
            Self::TransferPending => "transfer-pending",
            Self::Onboarded => "onboarded",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "uninitialized" => Ok(Self::Uninitialized),
            "onboarding" => Ok(Self::Onboarding),
            "recovery-pending" => Ok(Self::RecoveryPending),
            "transfer-pending" => Ok(Self::TransferPending),
            "onboarded" => Ok(Self::Onboarded),
            _ => Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultBootstrapManifestStatus {
    Pending,
    Committed,
}

impl VaultBootstrapManifestStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Committed => "committed",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "committed" => Ok(Self::Committed),
            _ => Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVaultBootstrapProfile {
    pub main_store_locator: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredVaultBootstrapProfile {
    pub schema_version: u64,
    pub main_store_locator: String,
    pub lifecycle: VaultBootstrapLifecycle,
    pub committed_generation: u64,
    pub pending_generation: Option<u64>,
    pub main_store_applied_generation: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(PartialEq, Eq)]
pub struct NewVaultBootstrapManifest {
    pub lifecycle: VaultBootstrapLifecycle,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub lineage_id: String,
    pub revoked: bool,
    pub wraps: Vec<NewVaultRootWrap>,
}

#[derive(PartialEq, Eq)]
pub struct StoredVaultBootstrapManifest {
    pub generation: u64,
    pub status: VaultBootstrapManifestStatus,
    pub lifecycle: VaultBootstrapLifecycle,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub lineage_id: String,
    pub revoked: bool,
    pub wraps: Vec<StoredVaultRootWrap>,
    pub created_at_unix_ms: u64,
    pub committed_at_unix_ms: Option<u64>,
}
