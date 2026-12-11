use crate::runtime_foundation::command_status::LocalRuntimeState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesAuthorityError {
    LocalUnlockRequired,
    LocalStoreRequired(LocalRuntimeState),
    AccountBindingRequired,
    AccountVerificationRequired(crate::SyncGateRefusal),
    SpaceGrantRequired,
    FilesStreamGrantRequired,
    SpaceGrantMismatch,
    InvalidFileAuthority,
    PublishDenied,
    SpaceClosed,
    MemberRevoked,
    DeviceRevoked,
    ProviderUnavailable,
    RuntimeUnavailable(crate::SyncGateRefusal),
    RestorePendingRevalidation,
}

impl FilesAuthorityError {
    pub fn gate_failure(
        &self,
    ) -> crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure {
        crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
            self.diagnostic_class(),
            self.legacy_class(),
        )
    }

    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        if let Self::AccountVerificationRequired(reason) | Self::RuntimeUnavailable(reason) = self {
            reason.public_class()
        } else {
            self.legacy_class()
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalUnlockRequired => crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            Self::LocalStoreRequired(state) => {
                crate::RuntimeStateFailureSite::FilesAuthorityStore.class(*state)
            }
            Self::AccountBindingRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
            }
            Self::AccountVerificationRequired(reason) => reason.diagnostic_class(),
            Self::SpaceGrantRequired => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_REQUIRED
            }
            Self::FilesStreamGrantRequired => {
                crate::RuntimeDiagnosticErrorClass::FILES_STREAM_GRANT_REQUIRED
            }
            Self::SpaceGrantMismatch => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH
            }
            Self::InvalidFileAuthority => {
                crate::RuntimeDiagnosticErrorClass::INVALID_FILE_AUTHORITY
            }
            Self::PublishDenied => crate::RuntimeDiagnosticErrorClass::SPACE_PUBLISH_DENIED,
            Self::SpaceClosed => crate::RuntimeDiagnosticErrorClass::SPACE_CLOSED,
            Self::MemberRevoked => crate::RuntimeDiagnosticErrorClass::MEMBER_REVOKED,
            Self::DeviceRevoked => crate::RuntimeDiagnosticErrorClass::DEVICE_REVOKED,
            Self::ProviderUnavailable => crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
            Self::RuntimeUnavailable(reason) => reason.diagnostic_class(),
            Self::RestorePendingRevalidation => {
                crate::RuntimeDiagnosticErrorClass::RESTORE_PENDING_REVALIDATION
            }
        }
    }

    pub fn legacy_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalUnlockRequired => crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            Self::LocalStoreRequired(_) => crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            Self::AccountBindingRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
            }
            Self::AccountVerificationRequired(reason) => reason.files_legacy_class(),
            Self::SpaceGrantRequired => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_REQUIRED
            }
            Self::FilesStreamGrantRequired => {
                crate::RuntimeDiagnosticErrorClass::FILES_STREAM_GRANT_REQUIRED
            }
            Self::SpaceGrantMismatch => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH
            }
            Self::InvalidFileAuthority => {
                crate::RuntimeDiagnosticErrorClass::INVALID_FILE_AUTHORITY
            }
            Self::PublishDenied => crate::RuntimeDiagnosticErrorClass::SPACE_PUBLISH_DENIED,
            Self::SpaceClosed => crate::RuntimeDiagnosticErrorClass::SPACE_CLOSED,
            Self::MemberRevoked => crate::RuntimeDiagnosticErrorClass::MEMBER_REVOKED,
            Self::DeviceRevoked => crate::RuntimeDiagnosticErrorClass::DEVICE_REVOKED,
            Self::ProviderUnavailable => crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
            Self::RuntimeUnavailable(reason) => reason.files_legacy_class(),
            Self::RestorePendingRevalidation => {
                crate::RuntimeDiagnosticErrorClass::RESTORE_PENDING_REVALIDATION
            }
        }
    }
}

pub fn file_authority_error_from_space_grant_reason(
    reason: crate::SyncGateRefusal,
) -> FilesAuthorityError {
    use crate::{SecurityFailureCode as Code, SyncGateRefusal as Gate};
    match reason {
        Gate::Security(Code::AccountBindingRequired | Code::AccountMismatch) => {
            FilesAuthorityError::AccountBindingRequired
        }
        Gate::DeviceRevoked => FilesAuthorityError::DeviceRevoked,
        Gate::MemberRevoked => FilesAuthorityError::MemberRevoked,
        Gate::GrantRevoked
        | Gate::SpaceGrantMismatch
        | Gate::Security(Code::SpaceCapabilityMismatch) => FilesAuthorityError::SpaceGrantMismatch,
        Gate::Security(Code::ProviderUnavailable) => FilesAuthorityError::ProviderUnavailable,
        Gate::SpaceGrantRequired => FilesAuthorityError::SpaceGrantRequired,
        other => FilesAuthorityError::RuntimeUnavailable(other),
    }
}

use facets_store::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesRuntimeError {
    ProviderCleanup {
        outcome: facets_store::ProviderCleanupOutcome,
        retry_after_ms: Option<u64>,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    LocalStoreNotOpen {
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    },
    Authority(FilesAuthorityError),
    Store(StoreError),
    FileTooLarge {
        size_bytes: usize,
        limit_bytes: usize,
    },
    MaterializationInProgress,
    MissingFileMetadata(crate::RuntimeDiagnosticErrorClass),
    InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass),
    MissingRelayConfig,
    QuotaDenied,
    StaleQuotaReservation,
    RelayDenied(facets_sync::RelayErrorCode),
    RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass),
    RemoteMaterializationUnavailable {
        stage: RemoteFileMaterializationStage,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    ObjectEdge {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
        http_status: Option<u16>,
    },
    ObjectBroker {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    PathEscape,
    Io {
        operation: &'static str,
        kind: std::io::ErrorKind,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    ShareLink(FileShareLinkRefusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileShareLinkRefusal {
    ViewNotOffered,
    FileInTrash,
    PreviewStillUploading,
    ExpiryOutOfRange,
    PasswordUnusable,
    NotMadeOnThisDevice,
    KeysUnavailable,
}

impl FileShareLinkRefusal {
    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::ViewNotOffered => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_VIEW_NOT_OFFERED
            }
            Self::FileInTrash => crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_FILE_IN_TRASH,
            Self::PreviewStillUploading => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_PREVIEW_STILL_UPLOADING
            }
            Self::ExpiryOutOfRange => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_EXPIRY_OUT_OF_RANGE
            }
            Self::PasswordUnusable => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_PASSWORD_UNUSABLE
            }
            Self::NotMadeOnThisDevice => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_NOT_MADE_ON_THIS_DEVICE
            }
            Self::KeysUnavailable => {
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_KEYS_UNAVAILABLE
            }
        }
    }
}

impl FilesRuntimeError {
    pub fn gate_failure(
        &self,
    ) -> crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure {
        crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
            self.diagnostic_class(),
            self.legacy_class(),
        )
    }

    pub fn io(
        operation: &'static str,
        kind: std::io::ErrorKind,
        site: crate::IoFailureSite,
    ) -> Self {
        Self::Io {
            operation,
            kind,
            diagnostic: site.class(kind),
        }
    }

    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        if let Self::Authority(error) = self {
            error.public_class()
        } else {
            self.legacy_class()
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::ProviderCleanup { diagnostic, .. } => *diagnostic,
            Self::LocalStoreNotOpen { state } => {
                crate::RuntimeStateFailureSite::FilesRuntimeStore.class(*state)
            }
            Self::Authority(error) => error.diagnostic_class(),
            Self::Store(error) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
            Self::FileTooLarge { .. } => crate::RuntimeDiagnosticErrorClass::FILE_TOO_LARGE,
            Self::MissingFileMetadata(diagnostic) => *diagnostic,
            Self::MaterializationInProgress => {
                crate::RuntimeDiagnosticErrorClass::FILE_MATERIALIZATION_IN_PROGRESS
            }
            Self::InvalidVerifiedEncryptionFrameContract(diagnostic) => *diagnostic,
            Self::MissingRelayConfig => crate::RuntimeDiagnosticErrorClass::MISSING_RELAY_CONFIG,
            Self::QuotaDenied => crate::RuntimeDiagnosticErrorClass::QUOTA_DENIED,
            Self::StaleQuotaReservation => {
                crate::RuntimeDiagnosticErrorClass::STALE_QUOTA_RESERVATION
            }
            Self::RelayDenied(code) => crate::diagnostics::runtime_relay_response_diagnostic_class(
                facets_sync::relay_error_response_error_class(
                    &facets_sync::RelayErrorResponse::new(*code),
                ),
            ),
            Self::RemoteMaterializationUnavailable { diagnostic, .. } => *diagnostic,
            Self::RemoteObjectStoreUnavailable(diagnostic) => *diagnostic,
            Self::ObjectEdge { diagnostic, .. } => *diagnostic,
            Self::ObjectBroker { diagnostic } => *diagnostic,
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::Io { diagnostic, .. } => *diagnostic,
            Self::ShareLink(refusal) => refusal.diagnostic_class(),
        }
    }

    pub fn legacy_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::ProviderCleanup { .. } => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_FILE_DURABILITY_UNAVAILABLE
            }
            Self::LocalStoreNotOpen { .. } => {
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            }
            Self::Authority(error) => error.legacy_class(),
            Self::Store(StoreError::SyncGateFailed { reason, .. }) => {
                crate::diagnostics::runtime_store_gate_diagnostic_class(*reason)
            }
            Self::Store(StoreError::StoreUnavailable { .. }) => {
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            }
            Self::Store(StoreError::ProjectOutsideSpace) => {
                crate::RuntimeDiagnosticErrorClass::PROJECT_OUTSIDE_SPACE
            }
            Self::Store(
                error @ (StoreError::Validation(_)
                | StoreError::Serialization(_)
                | StoreError::Filesystem { .. }
                | StoreError::TimeFormat
                | StoreError::InvariantViolation(_)
                | StoreError::NumericRange { .. }),
            ) => super::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
            Self::Store(_) => crate::RuntimeDiagnosticErrorClass::STORE_ERROR,
            Self::FileTooLarge { .. } => crate::RuntimeDiagnosticErrorClass::FILE_TOO_LARGE,
            Self::MissingFileMetadata(_) => {
                crate::RuntimeDiagnosticErrorClass::MISSING_FILE_METADATA
            }
            Self::MaterializationInProgress => {
                crate::RuntimeDiagnosticErrorClass::FILE_MATERIALIZATION_IN_PROGRESS
            }
            Self::InvalidVerifiedEncryptionFrameContract(_) => {
                crate::RuntimeDiagnosticErrorClass::INVALID_VERIFIED_ENCRYPTION_FRAME_CONTRACT
            }
            Self::MissingRelayConfig => crate::RuntimeDiagnosticErrorClass::MISSING_RELAY_CONFIG,
            Self::QuotaDenied => crate::RuntimeDiagnosticErrorClass::QUOTA_DENIED,
            Self::StaleQuotaReservation => {
                crate::RuntimeDiagnosticErrorClass::STALE_QUOTA_RESERVATION
            }
            Self::RelayDenied(_) => self.diagnostic_class(),
            Self::RemoteMaterializationUnavailable {
                stage: RemoteFileMaterializationStage::ObjectBinding,
                ..
            } => crate::RuntimeDiagnosticErrorClass::ORIGINAL_UPLOADING,
            Self::RemoteObjectStoreUnavailable(_)
            | Self::RemoteMaterializationUnavailable { .. } => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_FILE_DURABILITY_UNAVAILABLE
            }
            Self::ObjectEdge { .. } => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_FILE_DURABILITY_UNAVAILABLE
            }
            Self::ObjectBroker { .. } => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_FILE_DURABILITY_UNAVAILABLE
            }
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::Io { .. } => crate::RuntimeDiagnosticErrorClass::FILES_RUNTIME_IO_FAILED,
            Self::ShareLink(refusal) => refusal.diagnostic_class(),
        }
    }

    pub fn diagnostic_reason(&self) -> String {
        self.diagnostic_class().as_str().to_string()
    }

    pub fn persisted_reason(&self) -> String {
        match self {
            Self::ProviderCleanup { outcome, .. } => outcome.as_str().to_string(),
            Self::RemoteMaterializationUnavailable { stage, .. } => {
                stage.diagnostic_reason().to_string()
            }
            Self::ObjectEdge {
                diagnostic,
                http_status: Some(status),
            } => format!("{}.http-{status}", diagnostic.as_str()),
            Self::ObjectEdge {
                diagnostic,
                http_status: None,
            }
            | Self::ObjectBroker { diagnostic } => diagnostic.as_str().to_string(),
            Self::LocalStoreNotOpen { .. }
            | Self::Authority(_)
            | Self::Store(_)
            | Self::FileTooLarge { .. }
            | Self::MaterializationInProgress
            | Self::MissingFileMetadata(_)
            | Self::InvalidVerifiedEncryptionFrameContract(_)
            | Self::MissingRelayConfig
            | Self::QuotaDenied
            | Self::StaleQuotaReservation
            | Self::RelayDenied(_)
            | Self::RemoteObjectStoreUnavailable(_)
            | Self::PathEscape
            | Self::Io { .. }
            | Self::ShareLink(_) => self.reason().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteFileMaterializationStage {
    ContentKeyUnavailable,
    DownloadCapability,
    EdgeDownload,
    CiphertextIntegrity,
    ObjectBinding,
    CiphertextBinding,
    FrameDecrypt,
}

impl RemoteFileMaterializationStage {
    fn diagnostic_reason(self) -> &'static str {
        match self {
            Self::ContentKeyUnavailable => "cloud-file-materialization-content-key-unavailable",
            Self::DownloadCapability => "cloud-file-materialization-download-capability",
            Self::EdgeDownload => "cloud-file-materialization-edge-download",
            Self::CiphertextIntegrity => "cloud-file-materialization-ciphertext-integrity",
            Self::ObjectBinding => "cloud-file-materialization-object-binding",
            Self::CiphertextBinding => "cloud-file-materialization-ciphertext-binding",
            Self::FrameDecrypt => "cloud-file-materialization-frame-decrypt",
        }
    }
}

impl From<StoreError> for FilesRuntimeError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<crate::RuntimeStoreAccessError> for FilesRuntimeError {
    fn from(error: crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::SyncGateFailed { state, .. } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::Store(store_error) => Self::Store(store_error),
        }
    }
}

impl From<FilesAuthorityError> for FilesRuntimeError {
    fn from(error: FilesAuthorityError) -> Self {
        Self::Authority(error)
    }
}

impl From<FilesRuntimeError> for crate::SyncGateRefusal {
    fn from(error: FilesRuntimeError) -> Self {
        match error {
            FilesRuntimeError::LocalStoreNotOpen { .. } => Self::LocalStoreNotOpen,
            FilesRuntimeError::Authority(error) => Self::from(error),
            FilesRuntimeError::Store(StoreError::SyncGateFailed { reason, cause }) => {
                Self::Store(reason, cause)
            }
            FilesRuntimeError::Store(StoreError::StoreUnavailable { .. }) => {
                Self::Security(crate::SecurityFailureCode::StoreUnavailable)
            }
            error @ FilesRuntimeError::Store(_) => Self::StoreFailed(
                crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
                    error.diagnostic_class(),
                    error.legacy_class(),
                ),
            ),
            FilesRuntimeError::RelayDenied(facets_sync::RelayErrorCode::VerificationRequired) => {
                Self::AccountVerificationRequired
            }
            FilesRuntimeError::RelayDenied(facets_sync::RelayErrorCode::SessionExpired) => {
                Self::CloudSessionExpired
            }
            FilesRuntimeError::RelayDenied(facets_sync::RelayErrorCode::TemporarilyUnavailable) => {
                Self::RelayUnavailable
            }
            error => Self::Files(
                crate::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
                    error.diagnostic_class(),
                    error.public_class(),
                ),
            ),
        }
    }
}

impl From<FilesAuthorityError> for crate::SyncGateRefusal {
    fn from(error: FilesAuthorityError) -> Self {
        match error {
            FilesAuthorityError::LocalUnlockRequired => Self::Security(
                crate::SecurityFailureCode::HostLocalRoot(crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::LocalUnlockRequired),
            ),
            FilesAuthorityError::LocalStoreRequired(_) => Self::LocalStoreNotOpen,
            FilesAuthorityError::AccountBindingRequired => {
                Self::Security(crate::SecurityFailureCode::AccountBindingRequired)
            }
            FilesAuthorityError::AccountVerificationRequired(reason)
            | FilesAuthorityError::RuntimeUnavailable(reason) => reason,
            FilesAuthorityError::SpaceGrantRequired
            | FilesAuthorityError::FilesStreamGrantRequired => Self::SpaceGrantRequired,
            FilesAuthorityError::SpaceGrantMismatch => Self::SpaceGrantMismatch,
            FilesAuthorityError::InvalidFileAuthority => {
                Self::Security(crate::SecurityFailureCode::InvalidFileAuthority)
            }
            FilesAuthorityError::PublishDenied => {
                Self::Security(crate::SecurityFailureCode::SpacePublishDenied)
            }
            FilesAuthorityError::SpaceClosed => Self::Store(
                facets_store::SyncGateReason::SpaceClosed,
                facets_store::StoreSyncGateCause::Direct,
            ),
            FilesAuthorityError::MemberRevoked => Self::MemberRevoked,
            FilesAuthorityError::DeviceRevoked => Self::DeviceRevoked,
            FilesAuthorityError::ProviderUnavailable => {
                Self::Security(crate::SecurityFailureCode::ProviderUnavailable)
            }
            FilesAuthorityError::RestorePendingRevalidation => Self::RestorePendingRevalidation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileActionCaller {
    pub can_publish: bool,
    pub can_permanently_delete_files: bool,
    pub is_uploader: bool,
}

use facets_store::FileMaterializationState;
use std::path::PathBuf;
pub struct RestoreFileRequest {
    pub space_id: facets_sync::SpaceId,
    pub project_id: Option<String>,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub staged_path: PathBuf,
    pub revision_id: String,
    pub upload_job_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAssociatedProjectSummary {
    pub project_id: String,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileManifestSummary {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub origin_project_id: Option<String>,
    pub associated_project_ids: Vec<String>,
    pub associated_projects: Vec<FileAssociatedProjectSummary>,
    pub parent_folder_id: String,
    pub permitted_actions: Vec<FileAction>,
    pub revision_id: String,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
    pub materialization_state: FileMaterializationState,
    pub upload_state: FileUploadDurabilityState,
    pub upload_progress_percent: Option<u8>,
    pub upload_waits_for_storage: bool,
    pub upload_state_generation: Option<u64>,
    pub updated_at: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileUploadDurabilityState {
    Pending,
    Uploading,
    Finalizing,
    Durable,
    Retryable,
    FailedClosed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileAction {
    Rename,
    Move,
    Trash,
    Restore,
    AddToProject,
    RemoveFromProject,
    DeletePermanently,
    WithdrawUpload,
    ShareLink,
    ShareView,
}
impl FileUploadDurabilityState {
    pub fn permitted_actions(self, caller: FileActionCaller) -> Vec<FileAction> {
        if !caller.can_publish {
            return Vec::new();
        }
        match self {
            Self::Durable => {
                let mut actions = vec![
                    FileAction::Rename,
                    FileAction::Move,
                    FileAction::Trash,
                    FileAction::Restore,
                    FileAction::AddToProject,
                    FileAction::RemoveFromProject,
                    FileAction::ShareLink,
                ];
                if caller.can_permanently_delete_files {
                    actions.push(FileAction::DeletePermanently);
                }
                actions
            }
            Self::Pending | Self::Uploading | Self::Retryable if caller.is_uploader => {
                vec![FileAction::WithdrawUpload]
            }
            Self::FailedClosed if caller.can_permanently_delete_files => {
                vec![FileAction::DeletePermanently]
            }
            Self::Pending
            | Self::Uploading
            | Self::Finalizing
            | Self::Retryable
            | Self::FailedClosed => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectEdgeSourceError {
    TransferStopped,
    InvalidRange(crate::RuntimeDiagnosticErrorClass),
    NumericRange(crate::RuntimeDiagnosticErrorClass),
    LockUnavailable(crate::RuntimeDiagnosticErrorClass),
    Store(crate::RuntimeDiagnosticErrorClass),
    Io {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
}

pub trait ObjectEdgeByteSource: Send + Sync {
    fn size_bytes(&self) -> u64;

    fn read_range(
        &self,
        offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, ObjectEdgeSourceError>;
}

impl ObjectEdgeSourceError {
    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::TransferStopped => crate::RuntimeDiagnosticErrorClass::FILE_UPLOAD_CANCELLED,
            Self::InvalidRange(diagnostic) => *diagnostic,
            Self::NumericRange(diagnostic) => *diagnostic,
            Self::LockUnavailable(diagnostic) => *diagnostic,
            Self::Store(diagnostic) | Self::Io { diagnostic } => *diagnostic,
        }
    }
}
