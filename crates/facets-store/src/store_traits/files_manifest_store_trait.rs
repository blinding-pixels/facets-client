use crate::StoreError;
use crate::{
    FileRevisionRendition, FileShareRevocationTarget, FileShareWork, FileUploadJobState,
    NewFileContentKey, NewFileEncryptionFrame, NewFileFolderNode, NewFileIngestBundle,
    NewFileManifestRow, NewFileManifestTombstone, NewFileProjectAssociation, NewFileShareLink,
    NewFileUploadJob, NewRemoteFilesIndexProjection, StoredFileEncryptionFrame,
    StoredFileFolderNode, StoredFileManifestRow, StoredFileManifestTombstone,
    StoredFileProjectAssociation, StoredFileShareLinkSecret, StoredFileUploadJob,
    StoredLinkedFileDeletionNotice,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait FilesManifestStore: Send {
    fn create_file_ingest_bundle(
        &mut self,
        bundle: NewFileIngestBundle,
    ) -> Result<StoredFileManifestRow, StoreError>;

    fn create_file_root_folder_node(
        &mut self,
        node: NewFileFolderNode,
    ) -> Result<StoredFileFolderNode, StoreError>;

    fn load_file_root_folder_node_for_space(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<StoredFileFolderNode>, StoreError>;

    fn load_file_folder_node(
        &mut self,
        folder_id: &str,
    ) -> Result<Option<StoredFileFolderNode>, StoreError>;

    fn upsert_file_manifest_row(
        &mut self,
        row: NewFileManifestRow,
    ) -> Result<StoredFileManifestRow, StoreError>;

    fn load_file_manifest_row(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestRow>, StoreError>;

    fn list_file_manifest_rows(&mut self) -> Result<Vec<StoredFileManifestRow>, StoreError>;

    fn list_space_file_manifest_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError>;

    fn list_project_file_manifest_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        project_id: &str,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError>;

    fn upsert_file_project_association(
        &mut self,
        association: NewFileProjectAssociation,
    ) -> Result<StoredFileProjectAssociation, StoreError>;

    fn remove_file_project_association(
        &mut self,
        file_id: &str,
        project_id: &str,
    ) -> Result<(), StoreError>;

    fn list_file_project_associations(
        &mut self,
        file_id: &str,
    ) -> Result<Vec<StoredFileProjectAssociation>, StoreError>;

    fn apply_remote_files_index_projection(
        &mut self,
        projection: NewRemoteFilesIndexProjection,
    ) -> Result<StoredFileManifestRow, StoreError>;

    fn stage_file_encryption_frame(
        &mut self,
        row: NewFileEncryptionFrame,
    ) -> Result<(), StoreError>;

    fn discard_staged_file_encryption_frames(
        &mut self,
        staging_id: &str,
    ) -> Result<(), StoreError>;

    fn discard_abandoned_file_ingest_staging(&mut self) -> Result<(), StoreError>;

    fn replace_file_encryption_frames(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        rows: Vec<NewFileEncryptionFrame>,
    ) -> Result<Vec<StoredFileEncryptionFrame>, StoreError>;

    fn load_file_encryption_frame(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        frame_index: u64,
    ) -> Result<Option<StoredFileEncryptionFrame>, StoreError>;

    fn file_revision_ciphertext_size(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
    ) -> Result<Option<u64>, StoreError>;

    fn file_revision_encryption_frames_exist(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
    ) -> Result<bool, StoreError>;

    fn record_received_file_delete(
        &mut self,
        tombstone: NewFileManifestTombstone,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        deleted_by_device_id: Option<&str>,
    ) -> Result<StoredFileManifestTombstone, StoreError>;

    fn list_linked_file_deletion_notices(
        &mut self,
    ) -> Result<Vec<StoredLinkedFileDeletionNotice>, StoreError>;

    fn clear_linked_file_deletion_notice(
        &mut self,
        notice: &StoredLinkedFileDeletionNotice,
    ) -> Result<(), StoreError>;

    fn read_file_revision_ciphertext_range(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        ciphertext_offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, StoreError>;

    fn upsert_file_content_key(&mut self, key: NewFileContentKey) -> Result<(), StoreError>;

    fn record_file_share_link(&mut self, link: NewFileShareLink) -> Result<(), StoreError>;

    fn settle_file_share_create(
        &mut self,
        share_id: &str,
        expires_at_unix_seconds: Option<i64>,
    ) -> Result<(), StoreError>;

    fn load_file_share_link_secret(
        &mut self,
        share_id: &str,
    ) -> Result<Option<StoredFileShareLinkSecret>, StoreError>;

    fn list_file_share_link_ids(&mut self, file_id: &str) -> Result<Vec<String>, StoreError>;

    fn list_file_share_revocation_targets(
        &mut self,
        scope_id: &str,
    ) -> Result<Vec<FileShareRevocationTarget>, StoreError>;

    fn enqueue_file_share_revocation(
        &mut self,
        client_mutation_id: &str,
        scope_id: &str,
        target: &FileShareRevocationTarget,
    ) -> Result<(), StoreError>;

    fn forget_expired_made_share_links(&mut self, now_unix_seconds: i64) -> Result<(), StoreError>;

    fn list_due_file_share_work(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<FileShareWork>, StoreError>;

    fn settle_file_share_work(
        &mut self,
        work: &FileShareWork,
        next_retry_after_unix_ms: Option<u64>,
    ) -> Result<(), StoreError>;

    fn load_file_content_key(
        &mut self,
        file_id: &str,
        revision_id: &str,
    ) -> Result<Option<facets_crypto::FileContentKey>, StoreError>;

    fn upsert_file_upload_job(
        &mut self,
        job: NewFileUploadJob,
    ) -> Result<StoredFileUploadJob, StoreError>;

    fn mark_file_upload_job_failed_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError>;

    fn update_file_upload_job_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError>;

    fn reset_closed_file_upload_session_if_current(
        &mut self,
        job_id: &str,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError>;

    fn complete_file_upload_with_object_binding(
        &mut self,
        job: NewFileUploadJob,
        revision_object_id: &str,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
        binding: Option<crate::NewFileTreeObjectBinding>,
    ) -> Result<crate::FileTreeCommit<Option<StoredFileUploadJob>>, StoreError>;

    fn gate_file_ingest_abandon_if_safe(
        &mut self,
        file_id: &str,
        revision_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<bool, StoreError>;

    fn release_file_upload_jobs_parked_for_failure(
        &mut self,
        parked_failure: &str,
    ) -> Result<u64, StoreError>;

    fn load_file_upload_job(
        &mut self,
        job_id: &str,
    ) -> Result<Option<StoredFileUploadJob>, StoreError>;

    fn list_file_upload_jobs(&mut self) -> Result<Vec<StoredFileUploadJob>, StoreError>;

    fn list_due_file_upload_job_ids(&mut self, now_unix_ms: u64) -> Result<Vec<String>, StoreError>;

    fn upsert_file_manifest_tombstone(
        &mut self,
        tombstone: NewFileManifestTombstone,
    ) -> Result<StoredFileManifestTombstone, StoreError>;

    fn load_provider_cleanup_tombstone(
        &mut self,
        tombstone_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError>;

    fn save_tombstone_cleanup_request(
        &mut self,
        tombstone_id: &str,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError>;

    fn save_tombstone_object_cleanup_request(
        &mut self,
        tombstone_id: &str,
        rendition: crate::FileRevisionRendition,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError>;

    fn complete_tombstone_object_cleanup(
        &mut self,
        tombstone_id: &str,
        rendition: crate::FileRevisionRendition,
    ) -> Result<StoredFileManifestTombstone, StoreError>;

    fn load_file_manifest_tombstone(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError>;

    fn list_due_file_manifest_tombstone_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError>;


    fn list_file_manifest_tombstones(
        &mut self,
    ) -> Result<Vec<StoredFileManifestTombstone>, StoreError>;

    fn remove_file_manifest_state_for_tombstone(&mut self, file_id: &str)
        -> Result<(), StoreError>;

    fn hide_file_manifest_for_pending_permanent_delete(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError>;
}
}
