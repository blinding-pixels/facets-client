use crate::{
    AssociateFileWithProjectRequest, CreateProjectFileRequest, CreateSpaceFileRequest,
    FileActionReport, FileAuthorityContext, FileDownloadRequest, FileManifestSummary,
    FilePreviewDecision, FileRecoveryOutcome, FilesAuthorityError, FilesOpenFlowError,
    FilesPreviewPolicyError, FilesRuntimeError, HostMutationAppliedSummary, MaterializedFileHandle,
    QueryProjectFilesRequest, QuerySpaceFilesRequest, RemoveFileFromProjectRequest,
    RestoreFileRequest,
};
use facets_store::{FileAuthorityState, FileMaterializationState, StoredFileUploadJob};
#[cfg(any(test, feature = "test-support"))]
use facets_store::{
    NewFileEncryptionFrame, NewFileManifestRow, NewFileManifestTombstone, StoreError,
    StoredFileAccessSession, StoredFileAuthorityRecord, StoredFileEncryptionFrame,
    StoredFileManifestTombstone, StoredFileMetadata,
};

use super::{
    preview_grants::{default_export_root, MaterializedArtifact},
    tree_manifest_projection::build_files_index_entry,
};

#[path = "delegation/files_cloud_lifecycle_operations.rs"]
mod cloud_lifecycle;
#[path = "delegation/files_document_embed_operations.rs"]
mod document_embeds;
#[path = "delegation/files_runtime_facade.rs"]
mod runtime_facade;
#[path = "delegation/file_share_link_operations.rs"]
mod share_links;
#[path = "delegation/files_tree_topology_operations.rs"]
mod tree_topology;

pub(in crate::files) use cloud_lifecycle::{upload_job_is_withdrawn, upload_session_landed};
pub use document_embeds::{DocumentFileUsage, EmbedFileInDocumentRequest, EmbedFileSource};
pub use runtime_facade::report_files_failure;
pub use share_links::{
    CreateFileShareLinkRequest, CreatedFileShareLink, FileShareAccess, FileShareLinkSummary,
};
