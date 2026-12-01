use crate::validation::required_text_is_invalid;
use crate::{
    validate_file_id, validate_revision_id, validate_scope_id, validate_space_id,
    NewFileAuthorityRecord, NewFileMetadata, StoreError,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileRevisionRendition {
    Original,
    Preview,
}

impl FileRevisionRendition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Preview => "preview",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "original" => Some(Self::Original),
            "preview" => Some(Self::Preview),
            _ => None,
        }
    }
}

pub const FILE_PREVIEW_MAX_PLAINTEXT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePreviewFacts {
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub plaintext_size_bytes: u64,
    pub ciphertext_sha256: String,
    pub relay_file_id: String,
    pub relay_revision_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileManifestRow {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub origin_project_id: Option<String>,
    pub parent_folder_id: String,
    pub delete_authority_account_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub revision_id: String,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
    pub encryption_frame_count: u64,
    pub manifest_generation: u64,
    pub key_commitment: String,
    pub ciphertext_sha256: String,
    pub content_facts_json: String,
    pub preview: Option<FilePreviewFacts>,
}

pub struct NewFileIngestBundle {
    pub metadata: NewFileMetadata,
    pub manifest: NewFileManifestRow,
    pub content_key: NewFileContentKey,
    pub encryption_frames_staging_id: String,
    pub authority: NewFileAuthorityRecord,
    pub upload_jobs: Vec<NewFileUploadJob>,
    pub project_association: Option<NewFileProjectAssociation>,
    pub initial_tree_parent_node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileManifestRow {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub origin_project_id: Option<String>,
    pub parent_folder_id: String,
    pub delete_authority_account_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub revision_id: String,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
    pub encryption_frame_count: u64,
    pub manifest_generation: u64,
    pub key_commitment: String,
    pub ciphertext_sha256: String,
    pub content_facts_json: String,
    pub preview: Option<FilePreviewFacts>,
    pub preview_relay_object_id: Option<String>,
    pub revision_object_id: Option<String>,
    pub initial_tree_parent_node_id: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl StoredFileManifestRow {
    pub fn relay_revision_address(&self, rendition: FileRevisionRendition) -> Option<(&str, &str)> {
        match rendition {
            FileRevisionRendition::Original => Some((&self.file_id, &self.revision_id)),
            FileRevisionRendition::Preview => self.preview.as_ref().map(|preview| {
                (
                    preview.relay_file_id.as_str(),
                    preview.relay_revision_id.as_str(),
                )
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileFolderNode {
    pub folder_id: String,
    pub space_id: facets_sync::SpaceId,
    pub parent_folder_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileFolderNode {
    pub folder_id: String,
    pub space_id: facets_sync::SpaceId,
    pub parent_folder_id: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileProjectAssociation {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub project_id: String,
    pub associated_by: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileProjectAssociation {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub project_id: String,
    pub associated_by: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRemoteFilesIndexProjection {
    pub manifest: NewFileManifestRow,
    pub revision_object_id: Option<String>,
    pub preview_relay_object_id: Option<String>,
    pub project_associations: Vec<NewFileProjectAssociation>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFileEncryptionFrame {
    pub file_id: String,
    pub revision_id: String,
    pub rendition: FileRevisionRendition,
    pub frame_index: u64,
    pub ciphertext_bytes: Vec<u8>,
}

impl std::fmt::Debug for NewFileEncryptionFrame {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewFileEncryptionFrame")
            .field("file_id", &self.file_id)
            .field("revision_id", &self.revision_id)
            .field("rendition", &self.rendition)
            .field("frame_index", &self.frame_index)
            .field(
                "ciphertext_bytes",
                &format_args!("[{} bytes redacted]", self.ciphertext_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredFileEncryptionFrame {
    pub file_id: String,
    pub revision_id: String,
    pub rendition: FileRevisionRendition,
    pub frame_index: u64,
    pub ciphertext_bytes: Vec<u8>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredFileEncryptionFrame {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredFileEncryptionFrame")
            .field("file_id", &self.file_id)
            .field("revision_id", &self.revision_id)
            .field("rendition", &self.rendition)
            .field("frame_index", &self.frame_index)
            .field(
                "ciphertext_bytes",
                &format_args!("[{} bytes redacted]", self.ciphertext_bytes.len()),
            )
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

pub struct NewFileContentKey {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub revision_id: String,
    pub content_key: facets_crypto::FileContentKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileUploadJobState {
    PendingQuotaReservation,
    Uploading,
    Finalizing,
    Completed,
    FailedRetryable,
    FailedClosed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileUploadJob {
    pub job_id: String,
    pub file_id: String,
    pub revision_id: String,
    pub rendition: FileRevisionRendition,
    pub scope_id: facets_sync::ScopeId,
    pub relay_upload_session_id: Option<String>,
    pub relay_object_id: Option<String>,
    pub retry_count: u32,
    pub next_retry_after_unix_ms: Option<u64>,
    pub last_failure: Option<String>,
    pub state: FileUploadJobState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileUploadJob {
    pub job_id: String,
    pub file_id: String,
    pub revision_id: String,
    pub rendition: FileRevisionRendition,
    pub scope_id: facets_sync::ScopeId,
    pub relay_upload_session_id: Option<String>,
    pub relay_object_id: Option<String>,
    pub retry_count: u32,
    pub next_retry_after_unix_ms: Option<u64>,
    pub last_failure: Option<String>,
    pub state: FileUploadJobState,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileManifestTombstoneState {
    DeletePending,
    GcReady,
    DeleteCompleted,
    DeleteFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRevisionTombstoneTarget {
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub encrypted_size_bytes: u64,
    pub plaintext_size_bytes: u64,
    pub manifest_generation: u64,
    pub revision_object_id: Option<String>,
    pub client_mutation_id: String,
    pub cleanup_objects: Vec<FileTombstoneCleanupObject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTombstoneCleanupObject {
    pub rendition: FileRevisionRendition,
    pub object_id: String,
    pub relay_file_id: String,
    pub relay_revision_id: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTombstoneCleanupObject {
    pub object: FileTombstoneCleanupObject,
    pub signed_cleanup_request: Option<crate::SignedProviderCleanupRequest>,
    pub cleanup_completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileManifestTombstoneTarget {
    Revision(FileRevisionTombstoneTarget),
    Backup {
        backup_id: String,
        account_id: String,
        provider_object_key: String,
        provider_file_id: String,
    },
}

impl FileManifestTombstoneTarget {
    pub fn revision(&self) -> Result<&FileRevisionTombstoneTarget, StoreError> {
        match self {
            Self::Revision(revision) => Ok(revision),
            Self::Backup { .. } => Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileManifestTombstone {
    pub tombstone_id: String,
    pub target: FileManifestTombstoneTarget,
    pub reason: String,
    pub retry_count: u32,
    pub next_retry_after_unix_ms: Option<u64>,
    pub last_failure: Option<String>,
    pub state: FileManifestTombstoneState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileManifestTombstone {
    pub signed_cleanup_request: Option<crate::SignedProviderCleanupRequest>,
    pub cleanup_objects: Vec<StoredTombstoneCleanupObject>,
    pub tombstone_id: String,
    pub target: FileManifestTombstoneTarget,
    pub reason: String,
    pub retry_count: u32,
    pub next_retry_after_unix_ms: Option<u64>,
    pub last_failure: Option<String>,
    pub state: FileManifestTombstoneState,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

pub fn validate_file_manifest_row(row: &NewFileManifestRow) -> Result<(), StoreError> {
    validate_file_id(&row.file_id)?;
    validate_revision_id(&row.revision_id)?;
    validate_space_id(&row.space_id)?;
    validate_scope_id(&row.scope_id)?;
    validate_non_empty(&row.display_name)?;
    validate_non_empty(&row.parent_folder_id)?;
    validate_non_empty(&row.delete_authority_account_id)?;
    if [
        row.plaintext_size_bytes,
        row.encryption_frame_count,
        row.manifest_generation,
    ]
    .into_iter()
    .any(|value| value == 0 || i64::try_from(value).is_err())
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_optional_identifier(row.source_project_id.as_deref())?;
    validate_optional_identifier(row.origin_project_id.as_deref())?;
    validate_optional_extension(row.extension_hint.as_deref())?;
    validate_sha256_hex(&row.key_commitment)?;
    validate_sha256_hex(&row.ciphertext_sha256)?;
    if serde_json::from_str::<serde::de::IgnoredAny>(&row.content_facts_json).is_err() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if let Some(preview) = &row.preview {
        if preview.pixel_width == 0
            || preview.pixel_height == 0
            || preview.plaintext_size_bytes == 0
            || preview.plaintext_size_bytes > FILE_PREVIEW_MAX_PLAINTEXT_BYTES
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        validate_sha256_hex(&preview.ciphertext_sha256)?;
        validate_file_id(&preview.relay_file_id)?;
        validate_revision_id(&preview.relay_revision_id)?;
        if preview.relay_file_id == row.file_id || preview.relay_revision_id == row.revision_id {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_file_folder_node(node: &NewFileFolderNode) -> Result<(), StoreError> {
    validate_non_empty(&node.folder_id)?;
    validate_space_id(&node.space_id)?;
    if let Some(parent_folder_id) = node.parent_folder_id.as_deref() {
        validate_non_empty(parent_folder_id)?;
    }
    Ok(())
}

pub fn validate_file_project_association(
    association: &NewFileProjectAssociation,
) -> Result<(), StoreError> {
    validate_file_id(&association.file_id)?;
    validate_space_id(&association.space_id)?;
    validate_non_empty(&association.project_id)?;
    validate_non_empty(&association.associated_by)?;
    Ok(())
}

pub(crate) fn validate_remote_files_index_projection(
    projection: &NewRemoteFilesIndexProjection,
) -> Result<(), StoreError> {
    validate_file_manifest_row(&projection.manifest)?;
    if let Some(object_id) = projection.revision_object_id.as_deref() {
        facets_crypto::validate_b2_revision_object_id(object_id)
            .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
    }
    if let Some(object_id) = projection.preview_relay_object_id.as_deref() {
        facets_crypto::validate_b2_revision_object_id(object_id)
            .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
        if projection.manifest.preview.is_none() || projection.revision_object_id.is_none() {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    let mut project_ids = std::collections::BTreeSet::new();
    for association in &projection.project_associations {
        validate_file_project_association(association)?;
        if association.file_id != projection.manifest.file_id
            || association.space_id != projection.manifest.space_id
            || !project_ids.insert(association.project_id.as_str())
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_file_encryption_frame(
    row: &NewFileEncryptionFrame,
) -> Result<(), StoreError> {
    validate_file_encryption_frame_fields(&row.file_id, &row.revision_id, &row.ciphertext_bytes)
}

pub(crate) fn validate_file_content_key(row: &NewFileContentKey) -> Result<(), StoreError> {
    validate_file_id(&row.file_id)?;
    validate_space_id(&row.space_id)?;
    validate_revision_id(&row.revision_id)
}

pub(crate) fn validate_file_upload_job(job: &NewFileUploadJob) -> Result<(), StoreError> {
    validate_non_empty(&job.job_id)?;
    validate_file_id(&job.file_id)?;
    validate_revision_id(&job.revision_id)?;
    validate_scope_id(&job.scope_id)?;
    if let Some(session_id) = job.relay_upload_session_id.as_deref() {
        validate_non_empty(session_id)?;
    }
    if let Some(object_id) = job.relay_object_id.as_deref() {
        facets_crypto::validate_b2_revision_object_id(object_id)
            .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
        if job.relay_upload_session_id.is_none() {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_file_manifest_tombstone(
    tombstone: &NewFileManifestTombstone,
) -> Result<(), StoreError> {
    validate_non_empty(&tombstone.tombstone_id)?;
    validate_non_empty(&tombstone.reason)?;
    match &tombstone.target {
        FileManifestTombstoneTarget::Revision(revision) => {
            validate_file_id(&revision.file_id)?;
            validate_revision_id(&revision.revision_id)?;
            validate_scope_id(&revision.scope_id)?;
            crate::validate_client_mutation_id(&revision.client_mutation_id)?;
            for object in &revision.cleanup_objects {
                crate::validate_client_mutation_id(&object.client_mutation_id)?;
            }
            if revision.encrypted_size_bytes == 0
                || revision.plaintext_size_bytes == 0
                || revision.manifest_generation == 0
            {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
            let mut renditions = std::collections::BTreeSet::new();
            if revision
                .revision_object_id
                .iter()
                .any(|object_id| facets_crypto::validate_b2_revision_object_id(object_id).is_err())
                || revision.cleanup_objects.iter().any(|object| {
                    object.rendition != FileRevisionRendition::Preview
                        || !renditions.insert(object.rendition)
                        || facets_crypto::validate_b2_revision_object_id(&object.object_id).is_err()
                })
            {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
        }
        FileManifestTombstoneTarget::Backup {
            backup_id,
            account_id,
            provider_object_key,
            provider_file_id,
        } => {
            for value in [backup_id, account_id, provider_object_key, provider_file_id] {
                validate_non_empty(value)?;
            }
        }
    }
    match tombstone.state {
        FileManifestTombstoneState::DeletePending | FileManifestTombstoneState::GcReady => {
            if tombstone.next_retry_after_unix_ms.is_some() != tombstone.last_failure.is_some() {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
        }
        FileManifestTombstoneState::DeleteCompleted => {
            if tombstone.next_retry_after_unix_ms.is_some() || tombstone.last_failure.is_some() {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
        }
        FileManifestTombstoneState::DeleteFailed => {
            if tombstone.next_retry_after_unix_ms.is_some() || tombstone.last_failure.is_none() {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_stored_file_manifest_row(
    row: &StoredFileManifestRow,
) -> Result<(), StoreError> {
    if row.created_at_unix_ms == 0 || row.updated_at_unix_ms < row.created_at_unix_ms {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if [&row.revision_object_id, &row.preview_relay_object_id]
        .into_iter()
        .flatten()
        .any(|object_id| facets_crypto::validate_b2_revision_object_id(object_id).is_err())
        || (row.preview.is_none() && row.preview_relay_object_id.is_some())
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_file_manifest_row(&NewFileManifestRow {
        file_id: row.file_id.clone(),
        space_id: row.space_id.clone(),
        source_project_id: row.source_project_id.clone(),
        origin_project_id: row.origin_project_id.clone(),
        parent_folder_id: row.parent_folder_id.clone(),
        delete_authority_account_id: row.delete_authority_account_id.clone(),
        scope_id: row.scope_id.clone(),
        revision_id: row.revision_id.clone(),
        display_name: row.display_name.clone(),
        declared_media_type: row.declared_media_type.clone(),
        extension_hint: row.extension_hint.clone(),
        plaintext_size_bytes: row.plaintext_size_bytes,
        encryption_frame_count: row.encryption_frame_count,
        manifest_generation: row.manifest_generation,
        key_commitment: row.key_commitment.clone(),
        ciphertext_sha256: row.ciphertext_sha256.clone(),
        content_facts_json: row.content_facts_json.clone(),
        preview: row.preview.clone(),
    })
}

pub(crate) fn validate_stored_file_encryption_frame(
    row: &StoredFileEncryptionFrame,
) -> Result<(), StoreError> {
    if row.created_at_unix_ms == 0 || row.updated_at_unix_ms < row.created_at_unix_ms {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_file_encryption_frame_fields(&row.file_id, &row.revision_id, &row.ciphertext_bytes)
}

pub(crate) fn validate_stored_file_upload_job(job: &StoredFileUploadJob) -> Result<(), StoreError> {
    if job.created_at_unix_ms == 0 || job.updated_at_unix_ms < job.created_at_unix_ms {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_file_upload_job(&NewFileUploadJob {
        job_id: job.job_id.clone(),
        file_id: job.file_id.clone(),
        revision_id: job.revision_id.clone(),
        rendition: job.rendition,
        scope_id: job.scope_id.clone(),
        relay_upload_session_id: job.relay_upload_session_id.clone(),
        relay_object_id: job.relay_object_id.clone(),
        retry_count: job.retry_count,
        next_retry_after_unix_ms: job.next_retry_after_unix_ms,
        last_failure: job.last_failure.clone(),
        state: job.state,
    })
}

pub(crate) fn validate_stored_file_manifest_tombstone(
    tombstone: &StoredFileManifestTombstone,
) -> Result<(), StoreError> {
    if tombstone.created_at_unix_ms == 0
        || tombstone.updated_at_unix_ms < tombstone.created_at_unix_ms
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_file_manifest_tombstone(&NewFileManifestTombstone {
        tombstone_id: tombstone.tombstone_id.clone(),
        target: tombstone.target.clone(),
        reason: tombstone.reason.clone(),
        retry_count: tombstone.retry_count,
        next_retry_after_unix_ms: tombstone.next_retry_after_unix_ms,
        last_failure: tombstone.last_failure.clone(),
        state: tombstone.state,
    })
}

fn validate_non_empty(value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

fn validate_optional_identifier(value: Option<&str>) -> Result<(), StoreError> {
    if let Some(value) = value {
        validate_non_empty(value)?;
    }
    Ok(())
}

fn validate_optional_extension(value: Option<&str>) -> Result<(), StoreError> {
    if let Some(value) = value {
        let normalized = value.trim().trim_start_matches('.');
        if normalized.is_empty()
            || normalized.len() > 16
            || !normalized
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

fn validate_file_encryption_frame_fields(
    file_id: &str,
    revision_id: &str,
    ciphertext_bytes: &[u8],
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    if ciphertext_bytes.len()
        <= (facets_sync::relay::transport::object_broker::FILE_ENCRYPTION_FRAME_NONCE_BYTES
            + facets_sync::relay::transport::object_broker::FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)
            as usize
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

fn validate_sha256_hex(value: &str) -> Result<(), StoreError> {
    if facets_crypto::Sha256Hex::parse(value).is_err() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}
