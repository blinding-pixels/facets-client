#[path = "files/files_replay_restore_associations.rs"]
mod associations;
#[path = "files/files_materialization_authority.rs"]
mod authority;
#[path = "files/files_broker_upload_orchestration.rs"]
mod broker_client;
#[path = "files/files_plaintext_cleanup_recovery.rs"]
mod cleanup_and_recovery;
#[path = "files/files_borrowed_operation_modules.rs"]
mod delegation;
#[path = "files/document_file_embeds.rs"]
mod document_file_embeds;
pub use delegation::report_files_failure;
pub use delegation::{DocumentFileUsage, EmbedFileInDocumentRequest, EmbedFileSource};
pub use runtime::{FileUploadChange, FileUploadObserver};
#[path = "files/encryption_frame_padding.rs"]
mod encryption_frame_padding;
#[path = "files/files_runtime_errors.rs"]
mod errors;
#[path = "files/file_content_decrypt.rs"]
mod file_content_decrypt;
#[path = "files/file_content_key_carriage.rs"]
pub(crate) mod file_content_key_carriage;
#[path = "files/file_preview_renditions.rs"]
mod file_preview_renditions;
#[path = "files/file_upload_scheduler.rs"]
mod file_upload_scheduler;
#[path = "files/files_folder_mutations.rs"]
mod folders;
#[path = "files/files_plaintext_ingest_pipeline.rs"]
mod ingest_pipeline;
#[path = "files/files_manifest_queries.rs"]
mod manifest_query;
pub use search_projection::space_file_search_row_id;
#[path = "files/account_backup_cleanup.rs"]
mod account_backup_cleanup;
#[path = "files/files_materialization_store_lifecycle.rs"]
mod materialization_lifecycle;
#[path = "files/object_broker_transport.rs"]
mod object_broker_transport;
#[path = "files/object_edge_transport.rs"]
pub mod object_edge_transport;
#[path = "files/files_materialization_paths.rs"]
mod paths;
#[path = "files/permanent_delete.rs"]
mod permanent_delete;
#[path = "files/permanent_delete_projection.rs"]
mod permanent_delete_projection;
#[path = "files/files_preview_access_grants.rs"]
mod preview_grants;
#[path = "files/files_preview_materialization_policy.rs"]
mod preview_policy;
#[path = "files/remote_materialization.rs"]
mod remote_materialization;
#[path = "files/revision_delete.rs"]
mod revision_delete;
#[path = "files/files_revision_retention_limits.rs"]
mod revision_limits;
#[path = "files/files_runtime_state.rs"]
mod runtime;
#[path = "files/files_search_projection_refresh.rs"]
mod search_projection;
#[path = "files/files_store_access.rs"]
mod store;

#[path = "files/files_tree_mutation_operations.rs"]
pub(crate) mod tree;
#[path = "files/tree_baseline_content.rs"]
pub(crate) mod tree_baseline_content;
#[path = "files/tree_cloud_publication.rs"]
mod tree_cloud_publication;

#[path = "files/tree_manifest_projection.rs"]
pub(crate) mod tree_manifest_projection;
#[path = "files/tree_operation_author_signature.rs"]
pub(crate) mod tree_operation_author_signature;
#[path = "files/tree_operation_wire_record.rs"]
mod tree_operation_wire_record;
#[path = "files/tree_relay_checkpoints.rs"]
mod tree_relay_checkpoints;

#[cfg(feature = "test-support")]
pub use tree_baseline_content::empty_file_tree_join_state_for_test;
#[path = "files/tree_snapshot_publisher.rs"]
mod tree_snapshot_publisher;
#[path = "files/tree_sync_transport.rs"]
mod tree_sync_transport;
#[path = "files/files_operation_contracts.rs"]
mod types;

pub use authority::FilesAuthorityError;
pub use document_file_embeds::{
    FileEmbedAvailability, FileEmbedBytes, FileEmbedDisplay, FileEmbedLocalImage,
    FileEmbedOpenAction, FileEmbedRendition, FileEmbedSummary,
};
use errors::files_runtime_error_from_cloud_relay_config_error;
pub use errors::{
    files_runtime_error_to_store_access, FilesRuntimeError, RemoteFileMaterializationStage,
};
pub(crate) use ingest_pipeline::encryption_frame_aad;
pub(crate) use ingest_pipeline::FileIngestAuthority;
pub use object_broker_transport::{
    BeginDataBackupUploadRequest, CompleteDataBackupUploadRequest, DataBackupManifest,
    DataBackupUploadStatusRequest, FileRevisionUploadPart, FileRevisionUploadState,
    IssueDataBackupUploadGrantRequest, ObjectBrokerClient, RevisionCiphertextSource,
};
pub use paths::unique_session_suffix;
pub use preview_grants::{
    ExternalFileOpenHandler, FileActionReport, FileActionStatus, FilesOpenFlowError,
};
pub use preview_policy::{
    FilePreviewClass, FilePreviewDecision, FilePreviewDisposition, FilesPreviewPolicyError,
};
pub use revision_limits::{MAX_CLOUD_FILE_REVISION_BYTES, MAX_ENCRYPTED_FILE_FRAME_BYTES};
pub use runtime::FilesRuntime;
pub use store::FilesStoreHandle;
pub use tree_manifest_projection::FilesFolderLinkV1;
pub use types::{
    AssociateFileWithProjectRequest, CreateFileFolderRequest, CreateProjectFileRequest,
    CreateProjectFileSource, CreateSpaceFileRequest, DeleteFilePermanentlyRequest, FileAction,
    FileActionCaller, FileAssociatedProjectSummary, FileDownloadRequest, FileManifestSummary,
    FileTransferCompletionKind, FileTreeMutationSummary, FileTreeNodeSummary, FileTreeProjection,
    FileUploadDurabilityState, MoveFileNodeRequest, MoveFileNodeToTrashRequest,
    PrepareDeleteRequest, QueryFileTreeRequest, QueryProjectFilesRequest, QuerySpaceFilesRequest,
    RemoveFileFromProjectRequest, RenameFileNodeRequest, RestoreFileNodeFromTrashRequest,
    RestoreFileRequest, WithdrawFileUploadRequest,
};
pub(crate) use types::{
    DeleteAssociatedProjectSummary, DeleteConfirmationSummary, FileDeleteDrainReport,
    FileDownloadMaterializationRequest, FileRecoveryOutcome, FileTransferCompletion,
    FileUploadClock, FileUploadDrainReport, HostMutationAppliedSummary, MaterializedFileHandle,
    FILE_UPLOAD_MINIMUM_RETRY_DELAY_MS,
};

#[path = "files/provider_cleanup_signing.rs"]
mod provider_cleanup_signing;

#[path = "files/files_runtime_host.rs"]
mod files_runtime_host;
pub use files_runtime_host::FilesRuntimeHost;

pub struct RuntimeFiles<'a, H: FilesRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    files: &'a FilesRuntime,
    store: &'a crate::LocalStoreHandle,
    host: &'a H,
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        files: &'a FilesRuntime,
        store: &'a crate::LocalStoreHandle,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            diagnostics,
            files,
            store,
            host,
        }
    }
}

#[path = "files/files_courier_registration.rs"]
mod files_courier_registration;
pub use files_courier_registration::register_files_courier_receiver;
pub use files_courier_registration::FilesCourierReceiveHost;

pub(crate) use encryption_frame_padding::{
    estimated_encrypted_file_size, file_encryption_frame_count, file_encryption_frame_layout,
    file_fits_cloud_revision_limit, pad_plaintext_frame, unpadded_plaintext_frame,
    FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES, FILE_ENCRYPTION_FRAME_NONCE_BYTES,
    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
};
