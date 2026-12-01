use facets_crypto::{
    VaultPortabilityClass, VaultProviderFailure, VaultProviderKind, WrappedLocalRoot,
};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVaultMetadata {
    pub vault_id: String,
    pub schema_version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredVaultMetadata {
    pub vault_id: String,
    pub schema_version: u64,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredVaultBootstrapManifestState {
    pub vault_id: String,
    pub manifest_generation: u64,
    pub lineage_id: String,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredVaultBootstrapManifestState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredVaultBootstrapManifestState")
            .field("vault_id", &self.vault_id)
            .field("manifest_generation", &self.manifest_generation)
            .field("lineage_id", &"redacted")
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewVaultAccountBinding {
    pub vault_id: String,
    pub account_subject: String,
}

impl std::fmt::Debug for NewVaultAccountBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewVaultAccountBinding")
            .field("vault_id", &self.vault_id)
            .field("account_subject", &"redacted")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredVaultAccountBinding {
    pub vault_id: String,
    pub account_subject: String,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredVaultAccountBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredVaultAccountBinding")
            .field("vault_id", &self.vault_id)
            .field("account_subject", &"redacted")
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewVaultDeviceBinding {
    pub vault_id: String,
    pub device_binding_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
}

impl std::fmt::Debug for NewVaultDeviceBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewVaultDeviceBinding")
            .field("vault_id", &self.vault_id)
            .field("device_binding_id", &"redacted")
            .field("provider_kind", &self.provider_kind)
            .field("portability_class", &self.portability_class)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredVaultDeviceBinding {
    pub vault_id: String,
    pub device_binding_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredVaultDeviceBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredVaultDeviceBinding")
            .field("vault_id", &self.vault_id)
            .field("device_binding_id", &"redacted")
            .field("provider_kind", &self.provider_kind)
            .field("portability_class", &self.portability_class)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

#[derive(PartialEq, Eq)]
pub struct NewVaultRootWrap {
    pub vault_id: String,
    pub wrap_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
    pub root_generation: u64,
    pub wrapped_root: WrappedLocalRoot,
    pub recovery_root_binding_mac: Option<Vec<u8>>,
    pub public_metadata_json: String,
}

impl NewVaultRootWrap {
    pub fn try_clone(&self) -> Result<Self, VaultProviderFailure> {
        Ok(Self {
            vault_id: self.vault_id.clone(),
            wrap_id: self.wrap_id.clone(),
            provider_kind: self.provider_kind,
            portability_class: self.portability_class,
            root_generation: self.root_generation,
            wrapped_root: self.wrapped_root.try_clone()?,
            recovery_root_binding_mac: self.recovery_root_binding_mac.clone(),
            public_metadata_json: self.public_metadata_json.clone(),
        })
    }
}

#[derive(PartialEq, Eq)]
pub struct StoredVaultRootWrap {
    pub vault_id: String,
    pub wrap_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
    pub root_generation: u64,
    pub wrapped_root: WrappedLocalRoot,
    pub recovery_root_binding_mac: Option<Vec<u8>>,
    pub public_metadata_json: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceGrantState {
    Active,
    RemovalPending,
    Paused,
    Revoked,
    Denied,
    Unavailable,
}

impl SpaceGrantState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::RemovalPending => "removal-pending",
            Self::Paused => "paused",
            Self::Revoked => "revoked",
            Self::Denied => "denied",
            Self::Unavailable => "unavailable",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "removal-pending" => Ok(Self::RemovalPending),
            "paused" => Ok(Self::Paused),
            "revoked" => Ok(Self::Revoked),
            "denied" => Ok(Self::Denied),
            "unavailable" => Ok(Self::Unavailable),
            _ => Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceGrantRecord {
    pub vault_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub account_subject: String,
    pub participant_id: String,
    pub space_device_label: String,
    pub local_device_id: String,
    pub accepted_epoch: u64,
    pub grant_epoch: u64,
    pub grant_state: SpaceGrantState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceGrantRecord {
    pub vault_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub account_subject: String,
    pub participant_id: String,
    pub space_device_label: String,
    pub accepted_epoch: u64,
    pub grant_epoch: u64,
    pub grant_state: SpaceGrantState,
    pub updated_at_unix_ms: u64,
    pub local_device_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLockState {
    Locked,
    Paused,
}

impl VaultLockState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Paused => "paused",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "locked" => Ok(Self::Locked),
            "paused" => Ok(Self::Paused),
            _ => Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVaultSessionCheckpoint {
    pub vault_id: String,
    pub lock_state: VaultLockState,
    pub last_unlock_at_unix_ms: Option<u64>,
    pub last_lock_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredVaultSessionCheckpoint {
    pub vault_id: String,
    pub lock_state: VaultLockState,
    pub last_unlock_at_unix_ms: Option<u64>,
    pub last_lock_reason: Option<String>,
    pub updated_at_unix_ms: u64,
}

#[derive(PartialEq, Eq)]
pub struct NewVaultAuthorityBootstrap {
    pub metadata: NewVaultMetadata,
    pub account_binding: NewVaultAccountBinding,
    pub device_binding: NewVaultDeviceBinding,
    pub bootstrap_manifest_generation: u64,
    pub bootstrap_lineage_id: String,
    pub session_checkpoint: NewVaultSessionCheckpoint,
}

impl std::fmt::Debug for NewVaultAuthorityBootstrap {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewVaultAuthorityBootstrap")
            .field("metadata", &self.metadata)
            .field("account_binding", &self.account_binding)
            .field("device_binding", &self.device_binding)
            .field(
                "bootstrap_manifest_generation",
                &self.bootstrap_manifest_generation,
            )
            .field("bootstrap_lineage_id", &"redacted")
            .field("session_checkpoint", &self.session_checkpoint)
            .finish()
    }
}
