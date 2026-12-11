use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{
    apply_quarantine_marker, FilePreviewDecision, FilesPreviewPolicyError, MaterializedFileHandle,
};
use facets_store::{StoreError, StoredFileAccessSession};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq)]
pub struct ExternalOpenGrant {
    pub file_id: String,
    pub revision_id: String,
    pub absolute_path: PathBuf,
}

impl std::fmt::Debug for ExternalOpenGrant {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ExternalOpenGrant")
            .field("file_id", &self.file_id)
            .field("revision_id", &self.revision_id)
            .field("absolute_path", &"<redacted>")
            .finish()
    }
}

pub trait ExternalFileOpenHandler {
    fn open_granted_file(
        &mut self,
        grant: ExternalOpenGrant,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesOpenFlowError {
    LocalStoreNotOpen {
        state: LocalRuntimeState,
    },
    MissingFileMetadata(crate::RuntimeDiagnosticErrorClass),
    Unavailable(
        facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure,
    ),
    Store(StoreError, crate::RuntimeDiagnosticErrorClass),
    PathEscape,
    ExportRootUnavailable,
    Io {
        operation: &'static str,
        kind: std::io::ErrorKind,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    Quarantine(crate::QuarantineMarkingError),
    ExternalOpenFailed(crate::RuntimeDiagnosticErrorClass),
}

impl FilesOpenFlowError {
    pub fn gate_failure(
        &self,
    ) -> facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure
    {
        facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
            self.diagnostic_class(),
            self.public_class(),
        )
    }

    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { state } => {
                facets_runtime_foundation::RuntimeStateFailureSite::FilesOpenFlowStore.class(*state)
            }
            Self::MissingFileMetadata(diagnostic) => *diagnostic,
            Self::Unavailable(reason) => reason.diagnostic_class(),
            Self::Store(_, diagnostic) => *diagnostic,
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::ExportRootUnavailable => {
                crate::RuntimeDiagnosticErrorClass::EXPORT_ROOT_UNAVAILABLE
            }
            Self::Io { diagnostic, .. } => *diagnostic,
            Self::Quarantine(error) => error.diagnostic_class(),
            Self::ExternalOpenFailed(diagnostic) => *diagnostic,
        }
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { .. } => {
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            }
            Self::MissingFileMetadata(_) => {
                crate::RuntimeDiagnosticErrorClass::MISSING_FILE_METADATA
            }
            Self::Unavailable(reason) => reason.public_class(),
            Self::Store(StoreError::StoreUnavailable { .. }, _) => {
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            }
            Self::Store(_, _) => crate::RuntimeDiagnosticErrorClass::STORE_ERROR,
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::ExportRootUnavailable => {
                crate::RuntimeDiagnosticErrorClass::EXPORT_ROOT_UNAVAILABLE
            }
            Self::Io {
                operation: "copy-export-artifact",
                ..
            } => crate::RuntimeDiagnosticErrorClass::EXPORT_COPY_FAILED,
            Self::Io {
                operation: "create-export-dir",
                ..
            } => crate::RuntimeDiagnosticErrorClass::EXPORT_DIR_CREATE_FAILED,
            Self::Io { .. } => crate::RuntimeDiagnosticErrorClass::FILES_OPEN_FLOW_IO_FAILED,
            Self::Quarantine(crate::QuarantineMarkingError::Unsupported(_)) => {
                crate::RuntimeDiagnosticErrorClass::QUARANTINE_UNSUPPORTED
            }
            Self::Quarantine(crate::QuarantineMarkingError::Io(_, _)) => {
                crate::RuntimeDiagnosticErrorClass::QUARANTINE_MARKING_FAILED
            }
            Self::ExternalOpenFailed(_) => crate::RuntimeDiagnosticErrorClass::EXTERNAL_OPEN_FAILED,
        }
    }
}

impl From<StoreError> for FilesOpenFlowError {
    fn from(error: StoreError) -> Self {
        let diagnostic = facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error);
        Self::Store(error, diagnostic)
    }
}

impl From<FilesPreviewPolicyError> for FilesOpenFlowError {
    fn from(error: FilesPreviewPolicyError) -> Self {
        match error {
            FilesPreviewPolicyError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            FilesPreviewPolicyError::MissingFileMetadata(file_id) => {
                Self::MissingFileMetadata(file_id)
            }
            FilesPreviewPolicyError::Unavailable(reason) => Self::Unavailable(reason),
            FilesPreviewPolicyError::Store(store_error, diagnostic) => {
                Self::Store(store_error, diagnostic)
            }
            FilesPreviewPolicyError::PathEscape => Self::PathEscape,
            FilesPreviewPolicyError::Io {
                operation,
                kind,
                diagnostic,
            } => Self::Io {
                operation,
                kind,
                diagnostic,
            },
        }
    }
}

impl From<crate::RuntimeStoreAccessError> for FilesOpenFlowError {
    fn from(error: crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::SyncGateFailed { state, .. } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::Store(store_error) => Self::from(store_error),
        }
    }
}

impl From<crate::FilesRuntimeError> for FilesOpenFlowError {
    fn from(error: crate::FilesRuntimeError) -> Self {
        match error {
            crate::FilesRuntimeError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::FilesRuntimeError::Store(store_error) => Self::from(store_error),
            crate::FilesRuntimeError::MissingFileMetadata(file_id) => {
                Self::MissingFileMetadata(file_id)
            }
            crate::FilesRuntimeError::Authority(error) => Self::Unavailable(error.gate_failure()),
            crate::FilesRuntimeError::FileTooLarge { .. } => {
                Self::Unavailable(crate::RuntimeDiagnosticErrorClass::FILE_TOO_LARGE.into())
            }
            crate::FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(diagnostic) => {
                Self::Store(
                    StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                    diagnostic,
                )
            }
            crate::FilesRuntimeError::MissingRelayConfig
            | crate::FilesRuntimeError::QuotaDenied
            | crate::FilesRuntimeError::StaleQuotaReservation
            | crate::FilesRuntimeError::RelayDenied(_)
            | crate::FilesRuntimeError::ProviderCleanup { .. }
            | crate::FilesRuntimeError::RemoteObjectStoreUnavailable(_)
            | crate::FilesRuntimeError::RemoteMaterializationUnavailable { .. }
            | crate::FilesRuntimeError::ObjectEdge { .. }
            | crate::FilesRuntimeError::ObjectBroker { .. }
            | crate::FilesRuntimeError::MaterializationInProgress
            | crate::FilesRuntimeError::ShareLink(_) => Self::Unavailable(error.gate_failure()),
            crate::FilesRuntimeError::PathEscape => Self::PathEscape,
            crate::FilesRuntimeError::Io {
                operation,
                kind,
                diagnostic,
            } => Self::Io {
                operation,
                kind,
                diagnostic,
            },
        }
    }
}

impl From<crate::QuarantineMarkingError> for FilesOpenFlowError {
    fn from(error: crate::QuarantineMarkingError) -> Self {
        Self::Quarantine(error)
    }
}

use super::FilesRuntime;

impl FilesRuntime {
    #[cfg(feature = "test-support")]
    pub fn test_support_delete_file_access_sessions_for_file(
        &self,
        file_id: &str,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.delete_file_access_sessions_for_file(file_id)
    }

    pub(crate) fn delete_file_access_sessions_for_file(
        &self,
        file_id: &str,
    ) -> Result<(), crate::FilesRuntimeError> {
        for session in self.list_file_access_sessions()? {
            if session.file_id != file_id {
                continue;
            }
            self.remove_access_session_artifact(&session, "remove-file-access-session-artifact",crate::IoFailureSite::FilesIoFilesPreviewAccessGrantsDeleteFileAccessSessionsForFileRemoveAccessArtifact1)?;
            self.delete_file_access_session(&session.session_id)?;
        }
        Ok(())
    }

    pub(crate) fn remove_access_session_artifact(
        &self,
        session: &StoredFileAccessSession,
        operation: &'static str,
        site: crate::IoFailureSite,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.remove_relative_plaintext_file(&session.relative_artifact_path, operation, site)
    }

    pub(super) fn open_materialized_file_externally_with_handler<H: ExternalFileOpenHandler>(
        &self,
        artifact: MaterializedArtifact,
        handler: &mut H,
    ) -> Result<FileActionReport, FilesOpenFlowError> {
        if !artifact.decision.open_externally_allowed {
            return Err(FilesOpenFlowError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::EXTERNAL_OPEN_NOT_ALLOWED.into(),
            ));
        }

        apply_quarantine_if_supported(
            &artifact.absolute_path,
            &self.store,
            crate::RuntimeDiagnosticStage::EXTERNAL_OPEN,
            crate::RuntimeDiagnosticErrorClass::FILES_QUARANTINE_OPEN_EXTERNAL_CONTEXT,
        )?;
        handler
            .open_granted_file(ExternalOpenGrant {
                file_id: artifact.file_id.clone(),
                revision_id: artifact.revision_id.clone(),
                absolute_path: artifact.absolute_path,
            })
            .map_err(FilesOpenFlowError::ExternalOpenFailed)?;

        Ok(FileActionReport {
            file_id: artifact.file_id,
            revision_id: artifact.revision_id,
            status: FileActionStatus::Applied,
            unavailable_reason: None,
        })
    }

    pub(super) fn open_materialized_file_externally(
        &self,
        artifact: MaterializedArtifact,
    ) -> Result<FileActionReport, FilesOpenFlowError> {
        let mut opener = SystemExternalFileOpenHandler;
        self.open_materialized_file_externally_with_handler(artifact, &mut opener)
    }

    pub(super) fn export_materialized_file_to_directory(
        &self,
        artifact: MaterializedArtifact,
        export_root: &Path,
    ) -> Result<FileActionReport, FilesOpenFlowError> {
        if !artifact.decision.export_allowed {
            return Err(FilesOpenFlowError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::EXPORT_NOT_ALLOWED.into(),
            ));
        }

        std::fs::create_dir_all(export_root).map_err(|error| FilesOpenFlowError::Io {
            operation: "create-export-dir",
            kind: error.kind(),
        diagnostic: crate::IoFailureSite::FilesIoFilesPreviewAccessGrantsExportMaterializedFileToDirectoryDirectFailure1.class(error.kind()),
 })?;
        let destination_path = unique_export_destination(
            export_root,
            &artifact.file_id,
            &artifact.revision_id,
            artifact.extension_hint.as_deref(),
        )?;
        std::fs::copy(&artifact.absolute_path, &destination_path).map_err(|error| {
            FilesOpenFlowError::Io {
                operation: "copy-export-artifact",
                kind: error.kind(),
            diagnostic: crate::IoFailureSite::FilesIoFilesPreviewAccessGrantsExportMaterializedFileToDirectoryDirectFailure2.class(error.kind()),
 }
        })?;
        apply_quarantine_if_supported(
            &destination_path,
            &self.store,
            crate::RuntimeDiagnosticStage::FILE_EXPORT,
            crate::RuntimeDiagnosticErrorClass::FILES_QUARANTINE_EXPORT_CONTEXT,
        )?;

        Ok(FileActionReport {
            file_id: artifact.file_id,
            revision_id: artifact.revision_id,
            status: FileActionStatus::Applied,
            unavailable_reason: None,
        })
    }

    pub(super) fn materialized_artifact_from_handle(
        &self,
        file_id: &str,
        materialized: MaterializedFileHandle,
        decision: FilePreviewDecision,
    ) -> Result<MaterializedArtifact, FilesOpenFlowError> {
        let metadata = self
            .load_file_metadata(file_id)?
            .ok_or(FilesOpenFlowError::MissingFileMetadata(
            crate::RuntimeDiagnosticErrorClass::FILES_METADATA_MATERIALIZED_ARTIFACT_FROM_HANDLE_1,
        ))?;
        let materialized_relative_path =
            metadata
                .materialized_relative_path
                .clone()
                .ok_or(FilesOpenFlowError::Unavailable(
                    crate::RuntimeDiagnosticErrorClass::MATERIALIZED_ARTIFACT_MISSING.into(),
                ))?;
        let absolute_path = self
            .resolve_relative_path(&materialized_relative_path)
            .map_err(FilesOpenFlowError::from)?;
        let handle_matches_metadata = materialized.file_id == file_id
            && materialized.file_id == metadata.file_id
            && materialized.revision_id == metadata.revision_id
            && materialized.relative_path == materialized_relative_path
            && materialized.absolute_path == absolute_path
            && metadata
                .materialization_digest_sha256
                .as_deref()
                .is_some_and(|digest| digest == materialized.digest_sha256)
            && metadata.plaintext_size_bytes == Some(materialized.plaintext_size_bytes);
        if !handle_matches_metadata || !absolute_path.exists() {
            return Err(FilesOpenFlowError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::MATERIALIZED_ARTIFACT_MISSING.into(),
            ));
        }

        Ok(MaterializedArtifact {
            file_id: metadata.file_id,
            revision_id: metadata.revision_id,
            scope_id: metadata.scope_id,
            declared_media_type: metadata.declared_media_type,
            extension_hint: metadata.extension_hint,
            absolute_path,
            decision,
        })
    }
}

struct SystemExternalFileOpenHandler;

impl ExternalFileOpenHandler for SystemExternalFileOpenHandler {
    fn open_granted_file(
        &mut self,
        grant: ExternalOpenGrant,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        crate::platform::open_path_in_host(&grant.absolute_path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileActionStatus {
    Applied,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileActionReport {
    pub file_id: String,
    pub revision_id: String,
    pub status: FileActionStatus,
    pub unavailable_reason: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MaterializedArtifact {
    file_id: String,
    revision_id: String,
    scope_id: facets_sync::ScopeId,
    declared_media_type: Option<String>,
    extension_hint: Option<String>,
    absolute_path: PathBuf,
    decision: FilePreviewDecision,
}

pub(super) fn default_export_root() -> Result<PathBuf, FilesOpenFlowError> {
    let Some(home) = std::env::var_os("HOME") else {
        return Err(FilesOpenFlowError::ExportRootUnavailable);
    };

    Ok(PathBuf::from(home)
        .join(crate::platform::export_folder_name())
        .join("Facets Exports"))
}

fn unique_export_destination(
    export_root: &Path,
    file_id: &str,
    revision_id: &str,
    extension_hint: Option<&str>,
) -> Result<PathBuf, FilesOpenFlowError> {
    let extension = sanitize_export_extension(extension_hint);
    let stem = format!(
        "{}-{}",
        sanitize_export_component(file_id, "file"),
        sanitize_export_component(revision_id, "revision")
    );
    let initial = export_root.join(format!("{stem}.{extension}"));
    if !initial.exists() {
        return ensure_export_path_within_root(export_root, initial);
    }

    for index in 2.. {
        let candidate = export_root.join(format!("{stem}-{index}.{extension}"));
        if !candidate.exists() {
            return ensure_export_path_within_root(export_root, candidate);
        }
    }

    unreachable!("monotonic candidate search should always terminate")
}

fn apply_quarantine_if_supported(
    path: &Path,
    store: &super::FilesStoreHandle,
    stage: crate::RuntimeDiagnosticStage,
    context: crate::RuntimeDiagnosticErrorClass,
) -> Result<(), FilesOpenFlowError> {
    match apply_quarantine_marker(path) {
        Ok(()) => Ok(()),
        Err(error @ crate::QuarantineMarkingError::Unsupported(_)) => {
            store.record_failure(stage, context, error.diagnostic_class());
            Ok(())
        }
        Err(error) => {
            store.record_failure(stage, context, error.diagnostic_class());
            Err(FilesOpenFlowError::from(error))
        }
    }
}

fn sanitize_export_extension(extension_hint: Option<&str>) -> String {
    sanitize_export_component(
        extension_hint
            .map(|value| value.trim().trim_start_matches('.'))
            .filter(|value| !value.is_empty())
            .unwrap_or("bin"),
        "bin",
    )
}

fn sanitize_export_component(value: &str, fallback: &str) -> String {
    let mut sanitized = String::new();
    let mut last_was_separator = false;
    for character in value.trim().chars() {
        let next = if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            character.to_ascii_lowercase()
        } else {
            '-'
        };
        if next == '-' {
            if last_was_separator {
                continue;
            }
            last_was_separator = true;
        } else {
            last_was_separator = false;
        }
        sanitized.push(next);
    }
    let sanitized = sanitized.trim_matches('-').to_string();
    if sanitized.is_empty() {
        fallback.to_string()
    } else {
        sanitized
    }
}

fn ensure_export_path_within_root(
    export_root: &Path,
    candidate: PathBuf,
) -> Result<PathBuf, FilesOpenFlowError> {
    let canonical_root = export_root
        .canonicalize()
        .map_err(|error| FilesOpenFlowError::Io {
            operation: "canonicalize-export-root",
            kind: error.kind(),
        diagnostic: crate::IoFailureSite::FilesIoFilesPreviewAccessGrantsEnsureExportPathWithinRootDirectFailure1.class(error.kind()),
 })?;
    let candidate_file_name = candidate
        .file_name()
        .ok_or(FilesOpenFlowError::PathEscape)?
        .to_owned();
    let canonical_candidate_parent = candidate
        .parent()
        .ok_or(FilesOpenFlowError::PathEscape)?
        .canonicalize()
        .map_err(|error| FilesOpenFlowError::Io {
            operation: "canonicalize-export-candidate",
            kind: error.kind(),
        diagnostic: crate::IoFailureSite::FilesIoFilesPreviewAccessGrantsEnsureExportPathWithinRootDirectFailure2.class(error.kind()),
 })?;
    let canonical_candidate = canonical_candidate_parent.join(candidate_file_name);
    if canonical_candidate.starts_with(&canonical_root) {
        Ok(candidate)
    } else {
        Err(FilesOpenFlowError::PathEscape)
    }
}
