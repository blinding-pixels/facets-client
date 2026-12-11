use serde::{Deserialize, Serialize};

pub const MAX_CLOUD_FILE_REVISION_BYTES: u64 = 100 * 1024 * 1024 * 1024;
pub const FILE_REVISION_B2_PART_SIZE_BYTES: u64 = 64 * 1024 * 1024;
pub const FILE_UPLOADS_IN_FLIGHT_PER_DEVICE: usize = 3;
pub const FILE_UPLOADS_IN_FLIGHT_PER_ACCOUNT: usize = 2 * FILE_UPLOADS_IN_FLIGHT_PER_DEVICE;
pub const FILE_UPLOAD_SLOT_WAIT: std::time::Duration =
    std::time::Duration::from_secs(crate::RelayClientConfig::DEFAULT_TIMEOUT.as_secs() - 2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    B2,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::B2 => "b2",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "b2" => Some(Self::B2),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaReservationRequest {
    pub reservation_id: String,
    pub encrypted_revision_size_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRevisionUploadTransport {
    SingleObject,
    B2NativeMultipart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRevisionUploadState {
    Pending,
    Uploading,
    ReadyToComplete,
    Available,
    Aborted,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeginFileRevisionUploadRequest {
    pub client_mutation_id: String,
    pub file_id: String,
    pub file_revision_id: String,
    pub scope_id: crate::ScopeId,
    pub quota: QuotaReservationRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRevisionUploadPart {
    pub part_number: u16,
    pub ciphertext_offset_bytes: u64,
    pub stored_size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeginFileRevisionUploadResponse {
    pub file_id: String,
    pub file_revision_id: String,
    pub object_id: String,
    pub upload_session_id: String,
    pub quota_reservation_id: String,
    pub transport: FileRevisionUploadTransport,
    pub parts: Vec<FileRevisionUploadPart>,
    pub expires_at_epoch_seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRevisionUploadStatusRequest {
    pub upload_session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRevisionUploadStatusResponse {
    pub file_id: String,
    pub file_revision_id: String,
    pub object_id: String,
    pub upload_session_id: String,
    pub state: FileRevisionUploadState,
    pub missing_parts: Vec<FileRevisionUploadPart>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtendFileRevisionUploadRequest {
    pub upload_session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRevisionUploadExtension {
    pub upload_session_id: String,
    pub expires_at_epoch_seconds: i64,
}

pub fn rebegun_file_revision_reservation_id(
    requested_reservation_id: &str,
    object_id: &str,
) -> String {
    format!("{requested_reservation_id}.{object_id}")
}

pub fn file_revision_reservation_answers_request(
    reservation_id: &str,
    requested_reservation_id: &str,
    object_id: &str,
) -> bool {
    reservation_id == requested_reservation_id
        || reservation_id
            == rebegun_file_revision_reservation_id(requested_reservation_id, object_id)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueFileRevisionUploadGrantRequest {
    pub upload_session_id: String,
    pub part_number: u16,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadEdgeCapabilityResponse {
    pub resource_id: String,
    pub upload_session_id: String,
    pub part_number: u16,
    pub lease_id: String,
    pub expires_at_epoch_seconds: i64,
    pub edge_url: String,
    pub edge_grant: String,
    pub stored_size_bytes: u64,
    pub wire_size_bytes: u64,
}

impl std::fmt::Debug for UploadEdgeCapabilityResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UploadEdgeCapabilityResponse")
            .field("resource_id", &self.resource_id)
            .field("upload_session_id", &self.upload_session_id)
            .field("part_number", &self.part_number)
            .field("lease_id", &self.lease_id)
            .field("expires_at_epoch_seconds", &self.expires_at_epoch_seconds)
            .field("edge_url", &"<redacted>")
            .field("edge_grant", &"<redacted>")
            .field("stored_size_bytes", &self.stored_size_bytes)
            .field("wire_size_bytes", &self.wire_size_bytes)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectDownloadEdgeCapabilityResponse {
    pub resource_id: String,
    pub lease_id: String,
    pub expires_at_epoch_seconds: i64,
    pub edge_url: String,
    pub edge_grant: String,
    pub object_size_bytes: u64,
    pub range_start_bytes: u64,
    pub range_length_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_ciphertext_sha256: Option<String>,
}

impl std::fmt::Debug for ObjectDownloadEdgeCapabilityResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ObjectDownloadEdgeCapabilityResponse")
            .field("resource_id", &self.resource_id)
            .field("lease_id", &self.lease_id)
            .field("expires_at_epoch_seconds", &self.expires_at_epoch_seconds)
            .field("edge_url", &"<redacted>")
            .field("edge_grant", &"<redacted>")
            .field("object_size_bytes", &self.object_size_bytes)
            .field("range_start_bytes", &self.range_start_bytes)
            .field("range_length_bytes", &self.range_length_bytes)
            .field(
                "expected_ciphertext_sha256",
                &self.expected_ciphertext_sha256,
            )
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompleteFileRevisionUploadRequest {
    pub client_mutation_id: String,
    pub upload_session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbortFileRevisionUploadRequest {
    pub client_mutation_id: String,
    pub upload_session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRevisionAvailabilityResponse {
    pub file_id: String,
    pub file_revision_id: String,
    pub object_id: String,
    pub ciphertext_size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEncryptionFrameDownloadRequest {
    pub file_id: String,
    pub file_revision_id: String,
    pub frame_index: u32,
    pub scope_id: crate::ScopeId,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEncryptionFrameDownloadResponse {
    pub file_id: String,
    pub file_revision_id: String,
    pub object_id: String,
    pub frame_index: u32,
    pub range_start_bytes: u64,
    pub range_length_bytes: u64,
    pub object_size_bytes: u64,
    pub lease_id: String,
    pub expires_at_epoch_seconds: i64,
    pub edge_url: String,
    pub edge_grant: String,
}

impl std::fmt::Debug for FileEncryptionFrameDownloadResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileEncryptionFrameDownloadResponse")
            .field("file_id", &self.file_id)
            .field("file_revision_id", &self.file_revision_id)
            .field("object_id", &self.object_id)
            .field("frame_index", &self.frame_index)
            .field("range_start_bytes", &self.range_start_bytes)
            .field("range_length_bytes", &self.range_length_bytes)
            .field("object_size_bytes", &self.object_size_bytes)
            .field("lease_id", &self.lease_id)
            .field("expires_at_epoch_seconds", &self.expires_at_epoch_seconds)
            .field("edge_url", &"<redacted>")
            .field("edge_grant", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteFileRevisionRequest {
    pub client_mutation_id: String,
    pub file_id: String,
    pub file_revision_id: String,
    pub scope_id: crate::ScopeId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFileRevisionResponse {
    pub provider_object_key: String,
    pub provider_file_id: String,
    pub deleted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceStorageUsageRequest {
    pub scope_id: crate::ScopeId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceStoragePool {
    Space,
    Account,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceStorageLedgerUsage {
    pub used_bytes: u64,
    pub limit_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceStorageUsage {
    pub pool: SpaceStoragePool,
    pub files_bytes: u64,
    pub ledger: Option<SpaceStorageLedgerUsage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingFileRevisionDeletesRequest {
    pub scope_id: crate::ScopeId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingFileRevisionDelete {
    pub file_id: String,
    pub file_revision_id: String,
    pub provider_object_key: String,
    pub provider_file_id: String,
}
