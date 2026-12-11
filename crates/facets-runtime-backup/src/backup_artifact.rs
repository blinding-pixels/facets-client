#[path = "backup_artifact/backup_artifact_binary_codec.rs"]
mod codec;
#[path = "backup_artifact/backup_artifact_local_file_io.rs"]
mod local_file;
#[path = "backup_artifact/backup_artifact_record_reader.rs"]
mod reader;
#[path = "backup_artifact/backup_artifact_record_writer.rs"]
mod writer;

use crate::{DataBackupFile, DataBackupImage, DataBackupImageError};
use facets_crypto::{VaultBackupEnvelopeError, VaultBackupPredecessor};
use serde::{Deserialize, Serialize};

pub const DATA_BACKUP_ARTIFACT_VERSION: u16 = 1;
pub const DATA_BACKUP_ARTIFACT_CHUNK_BYTES: usize = 8 * 1024 * 1024;

pub struct DataBackupArtifactWriteRequest {
    pub backup_id: String,
    pub backup_generation: u64,
    pub created_at_unix_ms: u64,
    pub predecessor: VaultBackupPredecessor,
}

impl DataBackupArtifactWriteRequest {
    pub fn for_local_file(created_at_unix_ms: u64) -> Self {
        Self {
            backup_id: uuid::Uuid::new_v4().to_string(),
            backup_generation: 1,
            created_at_unix_ms,
            predecessor: VaultBackupPredecessor::genesis(),
        }
    }
}

impl std::fmt::Debug for DataBackupArtifactWriteRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DataBackupArtifactWriteRequest")
            .field("backup_id", &"redacted")
            .field("backup_generation", &self.backup_generation)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("predecessor", &self.predecessor)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupArtifactSummary {
    pub record_count: u64,
    pub artifact_size_bytes: u64,
    pub manifest_digest_sha256: String,
    pub image_digest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupFileChunk {
    pub source_space_id: facets_sync::SpaceId,
    pub source_file_id: String,
    pub offset_bytes: u64,
    pub total_size_bytes: u64,
    pub bytes: Vec<u8>,
}

pub(crate) struct DataBackupArtifactRead {
    pub backup_id: String,
    pub backup_generation: u64,
    pub created_at_unix_ms: u64,
    pub image: DataBackupImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBackupJsonErrorCategory {
    Io,
    Syntax,
    Data,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataBackupArtifactError {
    AccountBindingUnavailable,
    VaultManifestUnavailable,
    LocalRootUnavailable,
    DeviceCertificateUnavailable,
    SemanticImage(DataBackupImageError),
    InvalidArtifact,
    UnsupportedArtifactVersion,
    Crypto(VaultBackupEnvelopeError),
    SourceFileUnavailable(crate::FilesRuntimeError),
    SourceFileChanged,
    Json {
        operation: &'static str,
        category: DataBackupJsonErrorCategory,
    },
    NumericRange(&'static str),
    AuthorityUnavailable {
        operation: &'static str,
        reason: &'static str,
    },
    ForeignAccountArtifact,
    Io {
        kind: std::io::ErrorKind,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    CleanupFailed {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
        primary: Option<Box<DataBackupArtifactError>>,
    },
    InvalidDestination,
    LocalFileCreateFailed,
    LocalFileSyncFailed,
    RecoveryPhraseUnavailable,
    RecoveryPhraseIncomplete,
    RecoveryPhraseMismatch,
    ReadFailed(std::io::ErrorKind),
    WriteFailed(std::io::ErrorKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBackupFailureReason {
    UnlockRequired,
    Opening,
    ConnectionRequired,
    RecoveryWordsRequired,
    ChooseAnotherFile,
    ChooseSaveLocation,
    FreeSpaceRequired,
    AccountLinkRequired,
    AccountVerificationRequired,
    AccountUnavailable,
    BackupUnavailable,
    TryAgain,
    Unavailable,
}

impl DataBackupFailureReason {
    pub fn from_authority_reason(reason: &str) -> Self {
        [
            ("local-unlock-required", Self::UnlockRequired),
            ("local-store-locked", Self::UnlockRequired),
            ("authority-unavailable", Self::UnlockRequired),
            ("local-store-not-open", Self::Opening),
            ("account-binding-required", Self::AccountLinkRequired),
            (
                "account-verification-required",
                Self::AccountVerificationRequired,
            ),
            ("account-link-required", Self::AccountLinkRequired),
            (
                "backup-account-binding-unavailable",
                Self::AccountUnavailable,
            ),
            (
                "backup-cloud-account-authority-unavailable",
                Self::AccountUnavailable,
            ),
            (
                "backup-cloud-account-deletion-requested",
                Self::AccountUnavailable,
            ),
            ("recovery-phrase-unconfirmed", Self::AccountUnavailable),
            ("account-session-invalid", Self::AccountLinkRequired),
            ("account-session-expired", Self::AccountLinkRequired),
            ("cloud-session-required", Self::ConnectionRequired),
            (
                "cloud-session-refresh-unavailable",
                Self::ConnectionRequired,
            ),
        ]
        .into_iter()
        .find_map(|(code, public)| (reason == code).then_some(public))
        .unwrap_or(Self::Unavailable)
    }

    pub fn from_cloud_config_error(error: &crate::RuntimeCloudRelayConfigError) -> Self {
        match error {
            crate::RuntimeCloudRelayConfigError::AccountVerification(
                crate::RuntimeSyncStartError::LocalStoreNotOpen {
                    state: crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
                },
            ) => Self::UnlockRequired,
            _ => Self::from_authority_reason(error.reason()),
        }
    }

    pub fn from_space_refusal(refusal: &crate::SpaceProjectMutationRefusal) -> Self {
        match refusal {
            crate::SpaceProjectMutationRefusal::Access(error) => {
                Self::data_backup_failure_from_store_error(error)
            }
            _ => Self::from_authority_reason(refusal.reason()),
        }
    }

    pub fn data_backup_failure_from_store_error(error: &crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                state: crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
            } => Self::UnlockRequired,
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. } => Self::Opening,
            _ => Self::from_authority_reason(error.reason()),
        }
    }

    pub fn from_files_error(error: &crate::FilesRuntimeError) -> Self {
        match error {
            crate::FilesRuntimeError::Authority(
                crate::FilesAuthorityError::LocalStoreRequired(
                    crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
                ),
            ) => Self::UnlockRequired,
            crate::FilesRuntimeError::Authority(error) => {
                Self::from_authority_reason(error.reason())
            }
            crate::FilesRuntimeError::LocalStoreNotOpen {
                state: crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
            } => Self::UnlockRequired,
            crate::FilesRuntimeError::LocalStoreNotOpen { .. } => Self::Opening,
            crate::FilesRuntimeError::Store(error) => {
                Self::data_backup_failure_from_store_error(&error.clone().into())
            }
            crate::FilesRuntimeError::Io { kind, .. } => match Self::from_io_kind(*kind) {
                Self::ChooseSaveLocation => Self::Unavailable,
                reason => reason,
            },
            crate::FilesRuntimeError::RemoteMaterializationUnavailable {
                stage: crate::RemoteFileMaterializationStage::CiphertextIntegrity,
                ..
            } => Self::Unavailable,
            crate::FilesRuntimeError::RemoteObjectStoreUnavailable(_)
            | crate::FilesRuntimeError::ObjectEdge { .. }
            | crate::FilesRuntimeError::ObjectBroker { .. }
            | crate::FilesRuntimeError::RemoteMaterializationUnavailable { .. } => {
                Self::ConnectionRequired
            }
            crate::FilesRuntimeError::ProviderCleanup { .. }
            | crate::FilesRuntimeError::FileTooLarge { .. }
            | crate::FilesRuntimeError::MaterializationInProgress
            | crate::FilesRuntimeError::MissingFileMetadata(_)
            | crate::FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(_)
            | crate::FilesRuntimeError::MissingRelayConfig
            | crate::FilesRuntimeError::QuotaDenied
            | crate::FilesRuntimeError::StaleQuotaReservation
            | crate::FilesRuntimeError::RelayDenied(_)
            | crate::FilesRuntimeError::PathEscape
            | crate::FilesRuntimeError::ShareLink(_) => Self::Unavailable,
        }
    }

    pub fn from_io_kind(kind: std::io::ErrorKind) -> Self {
        match kind {
            std::io::ErrorKind::StorageFull => Self::FreeSpaceRequired,
            std::io::ErrorKind::PermissionDenied
            | std::io::ErrorKind::ReadOnlyFilesystem
            | std::io::ErrorKind::NotFound
            | std::io::ErrorKind::AlreadyExists
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::IsADirectory
            | std::io::ErrorKind::NotADirectory => Self::ChooseSaveLocation,
            _ => Self::Unavailable,
        }
    }
}

impl DataBackupArtifactError {
    pub fn public_reason(&self) -> DataBackupFailureReason {
        use DataBackupFailureReason as Reason;
        match self {
            Self::AccountBindingUnavailable => Reason::AccountUnavailable,
            Self::LocalRootUnavailable => Reason::UnlockRequired,
            Self::SemanticImage(DataBackupImageError::AccountUnavailable(reason))
            | Self::AuthorityUnavailable { reason, .. } => Reason::from_authority_reason(reason),
            Self::SemanticImage(DataBackupImageError::StoreUnavailable(error)) => {
                Reason::data_backup_failure_from_store_error(error)
            }
            Self::SemanticImage(DataBackupImageError::FilesUnavailable(error))
            | Self::SourceFileUnavailable(error) => Reason::from_files_error(error),
            Self::SemanticImage(DataBackupImageError::InvalidLocalData(_))
            | Self::VaultManifestUnavailable
            | Self::DeviceCertificateUnavailable
            | Self::Json { .. }
            | Self::NumericRange(_)
            | Self::CleanupFailed { .. }
            | Self::LocalFileCreateFailed
            | Self::LocalFileSyncFailed => Reason::Unavailable,
            Self::InvalidArtifact
            | Self::UnsupportedArtifactVersion
            | Self::Crypto(_)
            | Self::ForeignAccountArtifact => Reason::ChooseAnotherFile,
            Self::SourceFileChanged => Reason::TryAgain,
            Self::InvalidDestination => Reason::ChooseSaveLocation,
            Self::RecoveryPhraseUnavailable => Reason::Unavailable,
            Self::RecoveryPhraseIncomplete | Self::RecoveryPhraseMismatch => {
                Reason::RecoveryWordsRequired
            }
            Self::Io { kind, .. } | Self::WriteFailed(kind) => Reason::from_io_kind(*kind),
            Self::ReadFailed(_) => Reason::ChooseAnotherFile,
        }
    }

    pub fn reason(&self) -> &str {
        match self {
            Self::AccountBindingUnavailable => "backup-account-binding-unavailable",
            Self::VaultManifestUnavailable => "backup-vault-manifest-unavailable",
            Self::LocalRootUnavailable => "backup-local-root-unavailable",
            Self::DeviceCertificateUnavailable => "backup-device-certificate-unavailable",
            Self::SemanticImage(error) => error.reason(),
            Self::InvalidArtifact => "backup-artifact-invalid",
            Self::UnsupportedArtifactVersion => "backup-artifact-version-unsupported",
            Self::Crypto(error) => error.diagnostic_reason(),
            Self::SourceFileUnavailable(error) => error.reason(),
            Self::SourceFileChanged => "backup-source-file-changed",
            Self::Json { operation, .. }
            | Self::NumericRange(operation)
            | Self::AuthorityUnavailable { operation, .. } => operation,
            Self::Io { diagnostic, .. } | Self::CleanupFailed { diagnostic, .. } => {
                diagnostic.as_str()
            }
            Self::ForeignAccountArtifact => "backup-artifact-foreign-account",
            Self::InvalidDestination => "backup-local-destination-invalid",
            Self::LocalFileCreateFailed => "backup-local-file-create-failed",
            Self::LocalFileSyncFailed => "backup-local-file-sync-failed",
            Self::RecoveryPhraseUnavailable => "backup-recovery-phrase-unavailable",
            Self::RecoveryPhraseIncomplete => "backup-recovery-phrase-incomplete",
            Self::RecoveryPhraseMismatch => "backup-recovery-phrase-mismatch",
            Self::ReadFailed(_) => "backup-artifact-read-failed",
            Self::WriteFailed(_) => "backup-artifact-write-failed",
        }
    }

    pub fn diagnostic_reason(&self) -> String {
        match self {
            Self::SourceFileUnavailable(error)
            | Self::SemanticImage(DataBackupImageError::FilesUnavailable(error)) => {
                error.diagnostic_reason()
            }
            Self::Json {
                operation,
                category,
            } => format!("{operation}.json-{}", category.as_str()),
            Self::NumericRange(operation) => format!("{operation}.numeric-range"),
            Self::AuthorityUnavailable { operation, reason } => {
                format!("{operation}.{reason}")
            }
            Self::CleanupFailed {
                diagnostic,
                primary: Some(primary),
            } => format!(
                "{}.after-{}",
                diagnostic.as_str(),
                primary.diagnostic_reason()
            ),
            Self::ReadFailed(kind) => crate::IoFailureSite::BackupArtifactRead
                .class(*kind)
                .as_str()
                .to_string(),
            Self::WriteFailed(kind) => crate::IoFailureSite::BackupArtifactWrite
                .class(*kind)
                .as_str()
                .to_string(),
            Self::Io { .. }
            | Self::CleanupFailed { primary: None, .. }
            | Self::AccountBindingUnavailable
            | Self::VaultManifestUnavailable
            | Self::LocalRootUnavailable
            | Self::DeviceCertificateUnavailable
            | Self::SemanticImage(
                DataBackupImageError::AccountUnavailable(_)
                | DataBackupImageError::StoreUnavailable(_)
                | DataBackupImageError::InvalidLocalData(_),
            )
            | Self::InvalidArtifact
            | Self::UnsupportedArtifactVersion
            | Self::Crypto(_)
            | Self::SourceFileChanged
            | Self::ForeignAccountArtifact
            | Self::InvalidDestination
            | Self::LocalFileCreateFailed
            | Self::LocalFileSyncFailed
            | Self::RecoveryPhraseUnavailable
            | Self::RecoveryPhraseIncomplete
            | Self::RecoveryPhraseMismatch => self.reason().to_string(),
        }
    }

    pub(crate) fn io(site: crate::IoFailureSite, error: std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            diagnostic: site.class(error.kind()),
        }
    }

    pub(crate) fn json(operation: &'static str, error: serde_json::Error) -> Self {
        Self::Json {
            operation,
            category: DataBackupJsonErrorCategory::from(error.classify()),
        }
    }
}

impl DataBackupJsonErrorCategory {
    fn as_str(self) -> &'static str {
        match self {
            Self::Io => "io",
            Self::Syntax => "syntax",
            Self::Data => "data",
            Self::Eof => "eof",
        }
    }
}

impl From<serde_json::error::Category> for DataBackupJsonErrorCategory {
    fn from(category: serde_json::error::Category) -> Self {
        match category {
            serde_json::error::Category::Io => Self::Io,
            serde_json::error::Category::Syntax => Self::Syntax,
            serde_json::error::Category::Data => Self::Data,
            serde_json::error::Category::Eof => Self::Eof,
        }
    }
}

impl std::fmt::Display for DataBackupArtifactError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.reason())
    }
}

impl std::error::Error for DataBackupArtifactError {}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DataBackupArtifactIndex {
    format_version: u16,
    backup_id: String,
    backup_generation: u64,
    created_at_unix_ms: u64,
    record_count: u64,
    chunk_size_bytes: u64,
    image_size_bytes: u64,
    image_digest_sha256: String,
    root_wraps: facets_crypto::VaultBackupRootWrapSet,
    files: Vec<DataBackupArtifactFileIndex>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DataBackupArtifactFileIndex {
    source_space_id: facets_sync::SpaceId,
    file: DataBackupFile,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DataBackupImageChunkHeader {
    record_index: u64,
    offset_bytes: u64,
    total_size_bytes: u64,
    final_chunk: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DataBackupFileChunkHeader {
    record_index: u64,
    source_space_id: facets_sync::SpaceId,
    source_file_id: String,
    offset_bytes: u64,
    total_size_bytes: u64,
    final_chunk: bool,
}

fn artifact_file_index(image: &DataBackupImage) -> Vec<DataBackupArtifactFileIndex> {
    image
        .spaces
        .iter()
        .flat_map(|space| {
            space
                .files
                .iter()
                .cloned()
                .map(|file| DataBackupArtifactFileIndex {
                    source_space_id: space.source_space_id.clone(),
                    file,
                })
        })
        .collect()
}

fn map_crypto_error(error: VaultBackupEnvelopeError) -> DataBackupArtifactError {
    DataBackupArtifactError::Crypto(error)
}
