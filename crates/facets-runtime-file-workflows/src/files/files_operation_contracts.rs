use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedFileHandle {
    pub file_id: String,
    pub revision_id: String,
    pub absolute_path: PathBuf,
    pub relative_path: String,
    pub digest_sha256: String,
    pub plaintext_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryProjectFilesRequest {
    pub space_id: facets_sync::SpaceId,
    pub project_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuerySpaceFilesRequest {
    pub space_id: facets_sync::SpaceId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryFileTreeRequest {
    pub space_id: facets_sync::SpaceId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateFileFolderRequest {
    pub space_id: facets_sync::SpaceId,
    pub parent_node_id: String,
    pub display_name: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameFileNodeRequest {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub display_name: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveFileNodeRequest {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub new_parent_node_id: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveFileNodeToTrashRequest {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreFileNodeFromTrashRequest {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub restored_parent_node_id: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CreateProjectFileRequest {
    pub space_id: facets_sync::SpaceId,
    pub project_id: String,
    pub declared_media_type: Option<String>,
    pub source: CreateProjectFileSource,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CreateSpaceFileRequest {
    pub space_id: facets_sync::SpaceId,
    pub declared_media_type: Option<String>,
    pub source: CreateProjectFileSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociateFileWithProjectRequest {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub project_id: String,
    pub client_mutation_id: String,
}

pub type RemoveFileFromProjectRequest = AssociateFileWithProjectRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostMutationAppliedSummary {
    pub generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepareDeleteRequest {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteAssociatedProjectSummary {
    pub project_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteConfirmationSummary {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub other_associated_projects: Vec<DeleteAssociatedProjectSummary>,
    pub used_in_documents: Vec<super::DocumentFileUsage>,
    pub delete_allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawFileUploadRequest {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteFilePermanentlyRequest {
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub client_mutation_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub enum CreateProjectFileSource {
    NativePickedPath(PathBuf),
    PlaintextBytes {
        display_name: String,
        plaintext_bytes: Vec<u8>,
    },
}

impl std::fmt::Debug for CreateProjectFileRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CreateProjectFileRequest")
            .field("space_id", &self.space_id)
            .field("project_id", &self.project_id)
            .field("declared_media_type", &self.declared_media_type)
            .field("source", &self.source)
            .finish()
    }
}

impl std::fmt::Debug for CreateProjectFileSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NativePickedPath(_) => formatter
                .debug_struct("NativePickedPath")
                .field("path", &"<host-owned path redacted>")
                .finish(),
            Self::PlaintextBytes {
                plaintext_bytes, ..
            } => formatter
                .debug_struct("PlaintextBytes")
                .field("display_name", &"<redacted>")
                .field(
                    "plaintext_bytes",
                    &format_args!("[{} bytes redacted]", plaintext_bytes.len()),
                )
                .finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeNodeSummary {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub parent_node_id: Option<String>,
    pub kind: facets_store::FileTreeNodeKind,
    pub file_id: Option<String>,
    pub display_name: String,
    pub sibling_order_key: String,
    pub trashed: bool,
    pub link: Option<super::tree_manifest_projection::FilesFolderLinkV1>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeProjection {
    pub space_id: facets_sync::SpaceId,
    pub root_node_id: String,
    pub trash_node_id: String,
    pub nodes: Vec<FileTreeNodeSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeMutationSummary {
    pub generation: u64,
    pub tree: FileTreeProjection,
}

pub use facets_runtime_foundation::FileActionCaller;

#[derive(Clone, PartialEq, Eq)]
pub struct FileDownloadRequest {
    pub file_id: String,
    pub revision_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_bytes: Vec<u8>,
    pub stale_after_unix_ms: Option<u64>,
}

impl std::fmt::Debug for FileDownloadRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileDownloadRequest")
            .field("file_id", &self.file_id)
            .field("revision_id", &self.revision_id)
            .field("scope_id", &self.scope_id)
            .field("declared_media_type", &self.declared_media_type)
            .field("extension_hint", &self.extension_hint)
            .field(
                "plaintext_bytes",
                &format_args!("[{} bytes redacted]", self.plaintext_bytes.len()),
            )
            .field("stale_after_unix_ms", &self.stale_after_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FileDownloadMaterializationRequest {
    pub(crate) file_id: String,
    pub(crate) revision_id: String,
    pub(crate) scope_id: facets_sync::ScopeId,
    pub(crate) declared_media_type: Option<String>,
    pub(crate) extension_hint: Option<String>,
    pub(crate) plaintext_size_bytes: u64,
    pub(crate) stale_after_unix_ms: Option<u64>,
}

impl std::fmt::Debug for FileDownloadMaterializationRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileDownloadMaterializationRequest")
            .field("file_id", &self.file_id)
            .field("revision_id", &self.revision_id)
            .field("scope_id", &self.scope_id)
            .field("declared_media_type", &self.declared_media_type)
            .field("extension_hint", &self.extension_hint)
            .field("plaintext_size_bytes", &self.plaintext_size_bytes)
            .field("stale_after_unix_ms", &self.stale_after_unix_ms)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileRecoveryOutcome {
    pub resumed_file_ids: Vec<String>,
    pub purged_file_ids: Vec<String>,
    pub reset_file_ids: Vec<String>,
    pub deferred_plaintext_cleanup: Option<(
        crate::RuntimeDiagnosticStage,
        crate::RuntimeDiagnosticErrorClass,
    )>,
}

impl FileRecoveryOutcome {
    pub(crate) fn defer_plaintext_removal(
        &mut self,
        stage: crate::RuntimeDiagnosticStage,
        removal: Result<(), crate::FilesRuntimeError>,
        store: &super::FilesStoreHandle,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<bool, crate::FilesRuntimeError> {
        let mut deferred = None;
        let removed =
            defer_failed_plaintext_removal(removal, &mut deferred, store, stage, context)?;
        if let Some(error) = deferred {
            self.deferred_plaintext_cleanup
                .get_or_insert((stage, error.diagnostic_class()));
        }
        Ok(removed)
    }
}

pub(crate) fn defer_failed_plaintext_removal(
    removal: Result<(), crate::FilesRuntimeError>,
    deferred: &mut Option<crate::FilesRuntimeError>,
    store: &super::FilesStoreHandle,
    stage: crate::RuntimeDiagnosticStage,
    context: crate::RuntimeDiagnosticErrorClass,
) -> Result<bool, crate::FilesRuntimeError> {
    match removal {
        Ok(()) => Ok(true),
        Err(error @ crate::FilesRuntimeError::Io { .. }) => {
            store.record_failure(stage, context, error.diagnostic_class());
            deferred.get_or_insert(error);
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

pub(crate) const FILE_UPLOAD_MINIMUM_RETRY_DELAY_MS: u64 = 30_000;

pub(crate) type FileUploadClock = dyn Fn() -> Option<u64> + Sync;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileUploadDrainReport {
    pub completed_file_ids: Vec<String>,
    pub retryable_file_ids: Vec<String>,
    pub failed_file_ids: Vec<String>,
}

impl FileUploadDrainReport {
    pub(crate) fn record_retryable_file(&mut self, file_id: String) {
        self.retryable_file_ids.push(file_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTransferCompletionKind {
    Upload,
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTransferCompletion {
    pub file_id: String,
    pub display_name: String,
    pub kind: FileTransferCompletionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDeleteDrainReport {
    pub cleanup_status_changed: bool,
    pub account_deletion_changed: bool,
    pub completed_file_ids: Vec<String>,
    pub retryable_file_ids: Vec<String>,
    pub failed_file_ids: Vec<String>,
}

pub use facets_runtime_foundation::runtime_foundation::files_contracts::{
    FileAction, FileAssociatedProjectSummary, FileManifestSummary, FileUploadDurabilityState,
    RestoreFileRequest,
};
