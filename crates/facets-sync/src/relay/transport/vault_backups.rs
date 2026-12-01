use serde::{Deserialize, Serialize};

use super::object_broker::{
    FileRevisionUploadPart, FileRevisionUploadState, FileRevisionUploadTransport,
    ObjectDownloadEdgeCapabilityResponse, UploadEdgeCapabilityResponse,
};

pub const VAULT_BACKUP_DOWNLOAD_CAPABILITY_HEADER: &str =
    "x-facets-vault-backup-download-capability";
pub const VAULT_BACKUP_RECOVERY_LINK_CHALLENGE_HEADER: &str =
    "x-facets-vault-backup-recovery-link-challenge";
pub const VAULT_BACKUP_RECOVERY_LINK_CODE_HEADER: &str = "x-facets-vault-backup-recovery-link-code";
pub const VAULT_BACKUP_RECOVERY_LINK_NONCE_HEADER: &str =
    "x-facets-vault-backup-recovery-link-nonce";
pub const VAULT_BACKUP_RECOVERY_LINK_CALLBACK_URI: &str = "facets://backup-recovery-callback";
pub const VAULT_BACKUP_RECOVERY_LINK_TTL_SECONDS: i64 = 10 * 60;

pub fn valid_vault_backup_recovery_link_lookup(
    challenge_id: &str,
    short_code: &str,
    nonce: &str,
) -> bool {
    challenge_id.starts_with("vbak_link_")
        && challenge_id.len() > "vbak_link_".len()
        && challenge_id.len() <= 96
        && challenge_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        && short_code.len() == 6
        && short_code.bytes().all(|byte| byte.is_ascii_digit())
        && (32..=128).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupRecoveryLinkRegistration {
    pub recovery_link_challenge_id: String,
    pub short_code: String,
    pub challenge_nonce: String,
    pub callback_uri: String,
    pub expires_at_epoch_seconds: i64,
}

impl std::fmt::Debug for VaultBackupRecoveryLinkRegistration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultBackupRecoveryLinkRegistration")
            .field("recovery_link_challenge_id", &"redacted")
            .field("short_code", &"redacted")
            .field("challenge_nonce", &"redacted")
            .field("callback_uri", &self.callback_uri)
            .field("expires_at_epoch_seconds", &self.expires_at_epoch_seconds)
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupRecoveryLinkAcknowledgementRequest {
    pub registration: VaultBackupRecoveryLinkRegistration,
}

impl std::fmt::Debug for VaultBackupRecoveryLinkAcknowledgementRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultBackupRecoveryLinkAcknowledgementRequest")
            .field("registration", &self.registration)
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupRecoveryLinkStatusResponse {
    pub status: String,
    pub expires_at_epoch_seconds: Option<i64>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupPendingDelete {
    pub tombstone_id: String,
    pub backup_id: String,
    pub file_name: String,
    pub file_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupDeleteCompletionRequest {
    pub facets_account_id: String,
    pub tombstone_id: String,
    pub client_mutation_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupPredecessor {
    pub backup_id: Option<String>,
    pub backup_generation: u64,
    pub artifact_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BeginDataBackupUploadRequest {
    pub client_mutation_id: String,
    pub backup_id: String,
    pub backup_generation: u64,
    pub predecessor: DataBackupPredecessor,
    pub artifact_size_bytes: u64,
    pub artifact_sha256: String,
    pub artifact_created_at_unix_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BeginDataBackupUploadResponse {
    pub backup_id: String,
    pub backup_generation: u64,
    pub upload_session_id: String,
    pub transport: FileRevisionUploadTransport,
    pub parts: Vec<FileRevisionUploadPart>,
    pub expires_at_epoch_seconds: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupUploadStatusRequest {
    pub upload_session_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupUploadStatusResponse {
    pub backup_id: String,
    pub upload_session_id: String,
    pub state: FileRevisionUploadState,
    pub missing_parts: Vec<FileRevisionUploadPart>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtendDataBackupUploadRequest {
    pub upload_session_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupUploadExtension {
    pub upload_session_id: String,
    pub expires_at_epoch_seconds: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueDataBackupUploadGrantRequest {
    pub upload_session_id: String,
    pub part_number: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompleteDataBackupUploadRequest {
    pub client_mutation_id: String,
    pub upload_session_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupManifest {
    pub backup_id: String,
    pub backup_generation: u64,
    pub artifact_size_bytes: u64,
    pub artifact_sha256: String,
    pub artifact_created_at_unix_ms: u64,
    pub completed_at_unix_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupGenerationsResponse {
    pub generations: Vec<DataBackupManifest>,
}

impl DataBackupGenerationsResponse {
    pub fn newest(&self) -> Option<&DataBackupManifest> {
        self.generations
            .iter()
            .max_by_key(|manifest| manifest.backup_generation)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupDownloadRequest {
    pub expected: DataBackupManifest,
}

pub type DataBackupUploadGrantResponse = UploadEdgeCapabilityResponse;
pub type DataBackupDownloadResponse = ObjectDownloadEdgeCapabilityResponse;
