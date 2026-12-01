use serde::{Deserialize, Serialize};

pub const MAX_CLOUD_FILE_REVISION_BYTES: u64 = 100 * 1024 * 1024 * 1024;
pub const MAX_ENCRYPTED_FILE_FRAME_BYTES: u64 = 8 * 1024 * 1024;
pub const FILE_ENCRYPTION_FRAME_NONCE_BYTES: u64 = 12;
pub const FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES: u64 = 16;
pub const FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES: u64 = MAX_ENCRYPTED_FILE_FRAME_BYTES - (64 * 1024);
pub const FULL_FILE_ENCRYPTION_RECORD_BYTES: u64 = FILE_ENCRYPTION_FRAME_NONCE_BYTES
    + FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES
    + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES;
const SMALL_FILE_MINIMUM_BYTES: u64 = 4 * 1024;
const SMALL_FILE_BUCKET_BYTES: u64 = 4 * 1024;
const LARGE_FILE_BUCKET_BYTES: u64 = 64 * 1024;
pub const MAX_FILE_ENCRYPTION_RECORDS_PER_REVISION: usize =
    MAX_CLOUD_FILE_REVISION_BYTES.div_ceil(FULL_FILE_ENCRYPTION_RECORD_BYTES) as usize;
pub const FILE_REVISION_B2_PART_SIZE_BYTES: u64 = 64 * 1024 * 1024;
pub const FILE_UPLOADS_IN_FLIGHT_PER_DEVICE: usize = 3;
pub const FILE_UPLOADS_IN_FLIGHT_PER_ACCOUNT: usize = 2 * FILE_UPLOADS_IN_FLIGHT_PER_DEVICE;
pub const FILE_UPLOAD_SLOT_WAIT: std::time::Duration =
    std::time::Duration::from_secs(crate::RelayClientConfig::DEFAULT_TIMEOUT.as_secs() - 2);

pub fn file_encryption_record_range_from_object_size(
    object_size_bytes: u64,
    frame_index: u32,
) -> Option<(u64, u64)> {
    let range_start_bytes =
        u64::from(frame_index).checked_mul(FULL_FILE_ENCRYPTION_RECORD_BYTES)?;
    let remaining = object_size_bytes.checked_sub(range_start_bytes)?;
    if remaining <= FILE_ENCRYPTION_FRAME_NONCE_BYTES + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES {
        return None;
    }
    Some((
        range_start_bytes,
        remaining.min(FULL_FILE_ENCRYPTION_RECORD_BYTES),
    ))
}

pub fn file_encryption_record_count(file_plaintext_size_bytes: u64) -> Option<u64> {
    (file_plaintext_size_bytes > 0)
        .then(|| file_plaintext_size_bytes.div_ceil(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES))
}

pub fn padded_file_encryption_frame_size(
    file_plaintext_size_bytes: u64,
    frame_plaintext_size_bytes: u64,
    is_final_frame: bool,
) -> Option<u64> {
    if file_plaintext_size_bytes == 0
        || frame_plaintext_size_bytes == 0
        || frame_plaintext_size_bytes > FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES
        || (!is_final_frame && frame_plaintext_size_bytes != FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES)
    {
        return None;
    }
    let padded_size = if is_final_frame {
        let bucket_bytes = if file_plaintext_size_bytes < SMALL_FILE_MINIMUM_BYTES {
            SMALL_FILE_MINIMUM_BYTES
        } else if file_plaintext_size_bytes < LARGE_FILE_BUCKET_BYTES {
            SMALL_FILE_BUCKET_BYTES
        } else {
            LARGE_FILE_BUCKET_BYTES
        };
        round_up(frame_plaintext_size_bytes, bucket_bytes)?
    } else {
        frame_plaintext_size_bytes
    };
    padded_size
        .checked_add(FILE_ENCRYPTION_FRAME_NONCE_BYTES)?
        .checked_add(FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)?
        .le(&MAX_ENCRYPTED_FILE_FRAME_BYTES)
        .then_some(padded_size)
}

pub fn file_encryption_record_layout(
    file_plaintext_size_bytes: u64,
    frame_index: u64,
) -> Option<(u64, u64, u64)> {
    let frame_count = file_encryption_record_count(file_plaintext_size_bytes)?;
    if frame_index >= frame_count {
        return None;
    }
    let plaintext_offset_bytes = frame_index.checked_mul(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES)?;
    let plaintext_size_bytes = file_plaintext_size_bytes
        .checked_sub(plaintext_offset_bytes)?
        .min(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES);
    let padded_plaintext_size_bytes = padded_file_encryption_frame_size(
        file_plaintext_size_bytes,
        plaintext_size_bytes,
        plaintext_size_bytes < FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
    )?;
    let record_offset_bytes = frame_index.checked_mul(FULL_FILE_ENCRYPTION_RECORD_BYTES)?;
    let record_size_bytes = FILE_ENCRYPTION_FRAME_NONCE_BYTES
        .checked_add(padded_plaintext_size_bytes)?
        .checked_add(FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)?;
    Some((plaintext_size_bytes, record_offset_bytes, record_size_bytes))
}

pub fn encrypted_file_revision_size(file_plaintext_size_bytes: u64) -> Option<u64> {
    let frame_count = file_encryption_record_count(file_plaintext_size_bytes)?;
    let (_, final_offset_bytes, final_record_size_bytes) =
        file_encryption_record_layout(file_plaintext_size_bytes, frame_count.checked_sub(1)?)?;
    final_offset_bytes.checked_add(final_record_size_bytes)
}

fn round_up(value: u64, boundary: u64) -> Option<u64> {
    value
        .checked_add(boundary.checked_sub(1)?)?
        .checked_div(boundary)?
        .checked_mul(boundary)
}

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

#[cfg(test)]
mod tests {
    use super::{
        encrypted_file_revision_size, file_encryption_record_count, file_encryption_record_layout,
        FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES, FILE_ENCRYPTION_FRAME_NONCE_BYTES,
        FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES, FULL_FILE_ENCRYPTION_RECORD_BYTES,
    };

    #[test]
    fn canonical_inline_record_layout_boundary_matrix() {
        let framing_bytes =
            FILE_ENCRYPTION_FRAME_NONCE_BYTES + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES;
        let cases = [
            (0, None, None, None),
            (
                1,
                Some(1),
                Some((1, 0, 4_096 + framing_bytes)),
                Some(4_096 + framing_bytes),
            ),
            (
                4_097,
                Some(1),
                Some((4_097, 0, 8_192 + framing_bytes)),
                Some(8_192 + framing_bytes),
            ),
            (
                65_535,
                Some(1),
                Some((65_535, 0, 65_536 + framing_bytes)),
                Some(65_536 + framing_bytes),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                Some(1),
                Some((
                    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                    0,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                )),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1,
                Some(2),
                Some((1, FULL_FILE_ENCRYPTION_RECORD_BYTES, 65_536 + framing_bytes)),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES + 65_536 + framing_bytes),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES * 2,
                Some(2),
                Some((
                    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                )),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES * 2),
            ),
        ];

        for (plaintext_size, expected_count, expected_final_layout, expected_object_size) in cases {
            assert_eq!(
                file_encryption_record_count(plaintext_size),
                expected_count,
                "record count for plaintext size {plaintext_size}"
            );
            assert_eq!(
                expected_count
                    .and_then(|count| { file_encryption_record_layout(plaintext_size, count - 1) }),
                expected_final_layout,
                "final record layout for plaintext size {plaintext_size}"
            );
            assert_eq!(
                encrypted_file_revision_size(plaintext_size),
                expected_object_size,
                "encoded object size for plaintext size {plaintext_size}"
            );
        }

        assert_eq!(
            file_encryption_record_layout(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1, 0),
            Some((
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                0,
                FULL_FILE_ENCRYPTION_RECORD_BYTES,
            ))
        );
        assert_eq!(
            file_encryption_record_layout(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1, 2),
            None
        );
        assert_eq!(encrypted_file_revision_size(u64::MAX), None);
    }
}
