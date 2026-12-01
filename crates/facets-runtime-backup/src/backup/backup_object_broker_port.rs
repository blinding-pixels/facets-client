use facets_runtime_foundation::{
    runtime_foundation::files_contracts::ObjectEdgeByteSource, FilesRuntimeError,
};
use facets_sync::relay::transport::{
    object_broker::FileRevisionUploadPart, object_broker::UploadEdgeCapabilityResponse,
    vault_backups::*,
};
use std::{io::Write, sync::Arc};

pub trait BackupObjectBrokerPort: Send + Sync + 'static {
    fn available_data_backups(
        &self,
        below_generation: Option<u64>,
    ) -> Result<DataBackupGenerationsResponse, FilesRuntimeError>;
    fn begin_data_backup_upload(
        &self,
        request: BeginDataBackupUploadRequest,
    ) -> Result<BeginDataBackupUploadResponse, FilesRuntimeError>;
    fn data_backup_upload_status(
        &self,
        request: DataBackupUploadStatusRequest,
    ) -> Result<DataBackupUploadStatusResponse, FilesRuntimeError>;
    fn extend_data_backup_upload_session(
        &self,
        request: ExtendDataBackupUploadRequest,
    ) -> Result<DataBackupUploadExtension, FilesRuntimeError>;
    fn issue_data_backup_upload_grant(
        &self,
        request: IssueDataBackupUploadGrantRequest,
    ) -> Result<UploadEdgeCapabilityResponse, FilesRuntimeError>;
    fn upload_data_backup_part(
        &self,
        backup_id: &str,
        upload_session_id: &str,
        part: &FileRevisionUploadPart,
        capability: &UploadEdgeCapabilityResponse,
        source: Arc<dyn ObjectEdgeByteSource>,
    ) -> Result<(), FilesRuntimeError>;
    fn complete_data_backup_upload(
        &self,
        request: CompleteDataBackupUploadRequest,
    ) -> Result<DataBackupManifest, FilesRuntimeError>;
    fn download_data_backup_to_writer(
        &self,
        manifest: &DataBackupManifest,
        writer: &mut dyn Write,
    ) -> Result<(), FilesRuntimeError>;
}
