use serde::{Deserialize, Serialize};

pub const FILE_AUTHORITY_CLEANUP_REASON_VAULT_LOCKED: &str = "vault-locked";
pub const FILE_AUTHORITY_CLEANUP_REASON_PROCESS_EXIT: &str = "process-exit";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAuthorityState {
    Active,
    CleanupPending,
    UnlockRequired,
    WorkspaceGrantRevoked,
    MemberRevoked,
    DeviceRevoked,
    ProviderUnavailable,
    RestorePendingRevalidation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileAuthorityRecord {
    pub file_id: String,
    pub revision_id: String,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub authority_state: FileAuthorityState,
    pub cleanup_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileAuthorityRecord {
    pub file_id: String,
    pub revision_id: String,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub authority_state: FileAuthorityState,
    pub cleanup_reason: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl StoredFileAuthorityRecord {
    pub fn allows_backup_recovery_rebind(&self) -> bool {
        matches!(
            (self.authority_state, self.cleanup_reason.as_deref()),
            (FileAuthorityState::Active, None)
                | (
                    FileAuthorityState::UnlockRequired,
                    Some(FILE_AUTHORITY_CLEANUP_REASON_VAULT_LOCKED)
                )
                | (
                    FileAuthorityState::UnlockRequired,
                    Some(FILE_AUTHORITY_CLEANUP_REASON_PROCESS_EXIT)
                )
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAccessSessionKind {
    Materialization,
    FileProvider,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAccessSessionState {
    Active,
    CleanupPending,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileAccessSession {
    pub session_id: String,
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub session_kind: FileAccessSessionKind,
    pub session_state: FileAccessSessionState,
    pub relative_artifact_path: String,
    pub closure_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileAccessSession {
    pub session_id: String,
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub session_kind: FileAccessSessionKind,
    pub session_state: FileAccessSessionState,
    pub relative_artifact_path: String,
    pub closure_reason: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRestoreState {
    RestoreHold,
    PendingRevalidation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileRestoreRecord {
    pub file_id: String,
    pub revision_id: String,
    pub restore_reference: String,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub restore_state: FileRestoreState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileRestoreRecord {
    pub file_id: String,
    pub revision_id: String,
    pub restore_reference: String,
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub restore_state: FileRestoreState,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}
