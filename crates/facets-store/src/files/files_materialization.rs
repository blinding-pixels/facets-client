use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMaterializationState {
    NotMaterialized,
    Materialized,
    EvictionPending,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileOperationKind {
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileJournalStage {
    Requested,
    LeaseAcquired,
    FetchingCiphertext,
    Verifying,
    Materializing,
    Materialized,
    Evicting,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileMetadata {
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub materialization_state: FileMaterializationState,
    pub plaintext_size_bytes: Option<u64>,
    pub materialization_digest_sha256: Option<String>,
    pub materialized_relative_path: Option<String>,
    pub materialization_generation: u64,
    pub stale_after_unix_ms: Option<u64>,
    pub revoked_at_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileMetadata {
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub materialization_state: FileMaterializationState,
    pub plaintext_size_bytes: Option<u64>,
    pub materialization_digest_sha256: Option<String>,
    pub materialized_relative_path: Option<String>,
    pub materialization_generation: u64,
    pub stale_after_unix_ms: Option<u64>,
    pub revoked_at_unix_ms: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileMaterializationJournal {
    pub file_id: String,
    pub attempt_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub operation_kind: FileOperationKind,
    pub stage: FileJournalStage,
    pub staged_relative_path: Option<String>,
    pub materialized_relative_path: Option<String>,
    pub plaintext_size_bytes: Option<u64>,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileMaterializationJournal {
    pub file_id: String,
    pub attempt_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub operation_kind: FileOperationKind,
    pub stage: FileJournalStage,
    pub staged_relative_path: Option<String>,
    pub materialized_relative_path: Option<String>,
    pub plaintext_size_bytes: Option<u64>,
    pub failure_reason: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}
