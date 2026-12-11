use crate::{
    apply_remote_files_index_projection_to_connection,
    complete_file_upload_with_object_binding_to_connection,
    create_file_ingest_bundle_to_connection, create_file_root_folder_node_to_connection,
    file_revision_ciphertext_size_from_connection,
    file_revision_encryption_frames_exist_from_connection,
    gate_file_ingest_abandon_if_safe_to_connection,
    hide_file_manifest_for_pending_permanent_delete_from_connection,
    list_file_manifest_rows_from_connection, list_file_manifest_tombstones_from_connection,
    list_file_project_associations_from_connection, list_file_upload_jobs_from_connection,
    list_project_file_manifest_rows_from_connection, list_space_file_manifest_rows_from_connection,
    load_file_content_key_from_connection, load_file_encryption_frame_from_connection,
    load_file_folder_node_from_connection, load_file_manifest_row_from_connection,
    load_file_manifest_tombstone_from_connection,
    load_file_root_folder_node_for_space_from_connection, load_file_upload_job_from_connection,
    mark_file_upload_job_failed_if_current_to_connection,
    read_file_revision_ciphertext_range_from_connection,
    release_file_upload_jobs_parked_for_failure_to_connection,
    remove_file_manifest_state_for_tombstone_from_connection,
    remove_file_project_association_from_connection, replace_file_encryption_frames_to_connection,
    reset_closed_file_upload_session_if_current_to_connection,
    update_file_upload_job_if_current_to_connection, upsert_file_content_key_to_connection,
    upsert_file_manifest_row_to_connection, upsert_file_manifest_tombstone_to_connection,
    upsert_file_project_association_to_connection, upsert_file_upload_job_to_connection,
    FileRevisionRendition, FilesManifestStore, NewFileContentKey, NewFileEncryptionFrame,
    NewFileFolderNode, NewFileIngestBundle, NewFileManifestRow, NewFileManifestTombstone,
    NewFileProjectAssociation, NewFileTreeObjectBinding, NewFileUploadJob,
    NewRemoteFilesIndexProjection, StoreError, StoredFileEncryptionFrame, StoredFileFolderNode,
    StoredFileManifestRow, StoredFileManifestTombstone, StoredFileProjectAssociation,
    StoredFileUploadJob, StoredLinkedFileDeletionNotice,
};

use super::SqlcipherLocalUpdateStore;

impl FilesManifestStore for SqlcipherLocalUpdateStore {
    fn load_provider_cleanup_tombstone(
        &mut self,
        tombstone_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
        measure_store_call!();
        crate::load_provider_cleanup_tombstone_from_connection(&self.connection, tombstone_id)
    }
    fn save_tombstone_cleanup_request(
        &mut self,
        tombstone_id: &str,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        measure_store_call!();
        crate::save_tombstone_cleanup_request_to_connection(
            &mut self.connection,
            tombstone_id,
            request,
        )
    }

    fn save_tombstone_object_cleanup_request(
        &mut self,
        tombstone_id: &str,
        rendition: crate::FileRevisionRendition,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        measure_store_call!();
        crate::save_tombstone_object_cleanup_request_to_connection(
            &mut self.connection,
            tombstone_id,
            rendition,
            request,
        )
    }

    fn complete_tombstone_object_cleanup(
        &mut self,
        tombstone_id: &str,
        rendition: crate::FileRevisionRendition,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        measure_store_call!();
        crate::complete_tombstone_object_cleanup_to_connection(
            &self.connection,
            tombstone_id,
            rendition,
        )
    }

    fn create_file_ingest_bundle(
        &mut self,
        bundle: NewFileIngestBundle,
    ) -> Result<StoredFileManifestRow, StoreError> {
        measure_store_call!();
        create_file_ingest_bundle_to_connection(&mut self.connection, bundle)
    }

    fn create_file_root_folder_node(
        &mut self,
        node: NewFileFolderNode,
    ) -> Result<StoredFileFolderNode, StoreError> {
        measure_store_call!();
        create_file_root_folder_node_to_connection(&mut self.connection, node)
    }

    fn load_file_root_folder_node_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredFileFolderNode>, StoreError> {
        measure_store_call!();
        load_file_root_folder_node_for_space_from_connection(&self.connection, space_id)
    }

    fn load_file_folder_node(
        &mut self,
        folder_id: &str,
    ) -> Result<Option<StoredFileFolderNode>, StoreError> {
        measure_store_call!();
        load_file_folder_node_from_connection(&self.connection, folder_id)
    }

    fn upsert_file_manifest_row(
        &mut self,
        row: NewFileManifestRow,
    ) -> Result<StoredFileManifestRow, StoreError> {
        measure_store_call!();
        upsert_file_manifest_row_to_connection(&mut self.connection, row)
    }

    fn load_file_manifest_row(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestRow>, StoreError> {
        measure_store_call!();
        load_file_manifest_row_from_connection(&self.connection, file_id)
    }

    fn list_file_manifest_rows(&mut self) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        measure_store_call!();
        list_file_manifest_rows_from_connection(&self.connection)
    }

    fn list_space_file_manifest_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        measure_store_call!();
        list_space_file_manifest_rows_from_connection(&self.connection, space_id)
    }

    fn list_project_file_manifest_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        measure_store_call!();
        list_project_file_manifest_rows_from_connection(&self.connection, space_id, project_id)
    }

    fn upsert_file_project_association(
        &mut self,
        association: NewFileProjectAssociation,
    ) -> Result<StoredFileProjectAssociation, StoreError> {
        measure_store_call!();
        upsert_file_project_association_to_connection(&mut self.connection, association)
    }

    fn remove_file_project_association(
        &mut self,
        file_id: &str,
        project_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        remove_file_project_association_from_connection(&mut self.connection, file_id, project_id)
    }

    fn list_file_project_associations(
        &mut self,
        file_id: &str,
    ) -> Result<Vec<StoredFileProjectAssociation>, StoreError> {
        measure_store_call!();
        list_file_project_associations_from_connection(&self.connection, file_id)
    }

    fn apply_remote_files_index_projection(
        &mut self,
        projection: NewRemoteFilesIndexProjection,
    ) -> Result<StoredFileManifestRow, StoreError> {
        measure_store_call!();
        apply_remote_files_index_projection_to_connection(&mut self.connection, projection)
    }

    fn stage_file_encryption_frame(
        &mut self,
        row: NewFileEncryptionFrame,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::stage_file_encryption_frame_to_connection(&self.connection, &row)
    }

    fn discard_staged_file_encryption_frames(
        &mut self,
        staging_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::discard_staged_file_encryption_frames_to_connection(&self.connection, staging_id)
    }

    fn discard_abandoned_file_ingest_staging(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        crate::discard_abandoned_file_ingest_staging_to_connection(&self.connection)
    }

    fn replace_file_encryption_frames(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        rows: Vec<NewFileEncryptionFrame>,
    ) -> Result<Vec<StoredFileEncryptionFrame>, StoreError> {
        measure_store_call!();
        replace_file_encryption_frames_to_connection(
            &mut self.connection,
            file_id,
            revision_id,
            rendition,
            rows,
        )
    }

    fn load_file_encryption_frame(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        frame_index: u64,
    ) -> Result<Option<StoredFileEncryptionFrame>, StoreError> {
        measure_store_call!();
        load_file_encryption_frame_from_connection(
            &self.connection,
            file_id,
            revision_id,
            rendition,
            frame_index,
        )
    }

    fn file_revision_ciphertext_size(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        file_revision_ciphertext_size_from_connection(
            &self.connection,
            file_id,
            revision_id,
            rendition,
        )
    }

    fn file_revision_encryption_frames_exist(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        file_revision_encryption_frames_exist_from_connection(
            &self.connection,
            file_id,
            revision_id,
            rendition,
        )
    }

    fn record_received_file_delete(
        &mut self,
        tombstone: NewFileManifestTombstone,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        deleted_by_device_id: Option<&str>,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        measure_store_call!();
        crate::files::record_received_file_delete_to_connection(
            &mut self.connection,
            tombstone,
            file_id,
            space_id,
            deleted_by_device_id,
        )
    }

    fn list_linked_file_deletion_notices(
        &mut self,
    ) -> Result<Vec<StoredLinkedFileDeletionNotice>, StoreError> {
        measure_store_call!();
        crate::files::list_linked_file_deletion_notices_from_connection(&self.connection)
    }

    fn clear_linked_file_deletion_notice(
        &mut self,
        notice: &StoredLinkedFileDeletionNotice,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::files::clear_linked_file_deletion_notice_in_connection(&self.connection, notice)
    }

    fn read_file_revision_ciphertext_range(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: FileRevisionRendition,
        ciphertext_offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, StoreError> {
        measure_store_call!();
        read_file_revision_ciphertext_range_from_connection(
            &self.connection,
            file_id,
            revision_id,
            rendition,
            ciphertext_offset_bytes,
            length_bytes,
        )
    }

    fn upsert_file_content_key(&mut self, key: NewFileContentKey) -> Result<(), StoreError> {
        measure_store_call!();
        upsert_file_content_key_to_connection(&mut self.connection, key)
    }

    fn record_file_share_link(&mut self, link: crate::NewFileShareLink) -> Result<(), StoreError> {
        measure_store_call!();
        crate::insert_file_share_link_in_connection(&self.connection, &link)
    }

    fn settle_file_share_create(
        &mut self,
        share_id: &str,
        expires_at_unix_seconds: Option<i64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::settle_file_share_create_in_connection(
            &self.connection,
            share_id,
            expires_at_unix_seconds,
        )
    }

    fn load_file_share_link_secret(
        &mut self,
        share_id: &str,
    ) -> Result<Option<crate::StoredFileShareLinkSecret>, StoreError> {
        measure_store_call!();
        crate::load_file_share_link_secret_from_connection(&self.connection, share_id)
    }

    fn list_file_share_link_ids(&mut self, file_id: &str) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        crate::list_file_share_link_ids_from_connection(&self.connection, file_id)
    }

    fn list_file_share_revocation_targets(
        &mut self,
        scope_id: &str,
    ) -> Result<Vec<crate::FileShareRevocationTarget>, StoreError> {
        measure_store_call!();
        crate::list_file_share_revocation_targets_from_connection(&self.connection, scope_id)
    }

    fn enqueue_file_share_revocation(
        &mut self,
        client_mutation_id: &str,
        scope_id: &str,
        target: &crate::FileShareRevocationTarget,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::enqueue_file_share_revocation_in_connection(
            &self.connection,
            client_mutation_id,
            scope_id,
            target,
        )
    }

    fn forget_expired_made_share_links(&mut self, now_unix_seconds: i64) -> Result<(), StoreError> {
        measure_store_call!();
        crate::forget_expired_made_share_links_in_connection(&self.connection, now_unix_seconds)
    }

    fn list_due_file_share_work(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<crate::FileShareWork>, StoreError> {
        measure_store_call!();
        crate::list_due_file_share_work_from_connection(&self.connection, now_unix_ms)
    }

    fn settle_file_share_work(
        &mut self,
        work: &crate::FileShareWork,
        next_retry_after_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::settle_file_share_work_in_connection(
            &self.connection,
            work,
            next_retry_after_unix_ms,
        )
    }

    fn load_file_content_key(
        &mut self,
        file_id: &str,
        revision_id: &str,
    ) -> Result<Option<facets_crypto::FileContentKey>, StoreError> {
        measure_store_call!();
        load_file_content_key_from_connection(&self.connection, file_id, revision_id)
    }

    fn upsert_file_upload_job(
        &mut self,
        job: NewFileUploadJob,
    ) -> Result<StoredFileUploadJob, StoreError> {
        measure_store_call!();
        upsert_file_upload_job_to_connection(&mut self.connection, job)
    }

    fn mark_file_upload_job_failed_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        measure_store_call!();
        mark_file_upload_job_failed_if_current_to_connection(
            &mut self.connection,
            job,
            expected_updated_at_unix_ms,
        )
    }

    fn update_file_upload_job_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_state: crate::FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        measure_store_call!();
        update_file_upload_job_if_current_to_connection(
            &mut self.connection,
            job,
            expected_state,
            expected_updated_at_unix_ms,
        )
    }

    fn reset_closed_file_upload_session_if_current(
        &mut self,
        job_id: &str,
        expected_state: crate::FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        measure_store_call!();
        reset_closed_file_upload_session_if_current_to_connection(
            &mut self.connection,
            job_id,
            expected_state,
            expected_updated_at_unix_ms,
        )
    }

    fn complete_file_upload_with_object_binding(
        &mut self,
        job: NewFileUploadJob,
        revision_object_id: &str,
        expected_state: crate::FileUploadJobState,
        expected_updated_at_unix_ms: u64,
        binding: Option<NewFileTreeObjectBinding>,
    ) -> Result<crate::FileTreeCommit<Option<StoredFileUploadJob>>, StoreError> {
        measure_store_call!();
        complete_file_upload_with_object_binding_to_connection(
            &mut self.connection,
            job,
            revision_object_id,
            expected_state,
            expected_updated_at_unix_ms,
            binding,
        )
    }

    fn gate_file_ingest_abandon_if_safe(
        &mut self,
        file_id: &str,
        revision_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        gate_file_ingest_abandon_if_safe_to_connection(
            &mut self.connection,
            file_id,
            revision_id,
            released_relay_upload_session_ids,
        )
    }

    fn release_file_upload_jobs_parked_for_failure(
        &mut self,
        parked_failure: &str,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        release_file_upload_jobs_parked_for_failure_to_connection(&self.connection, parked_failure)
    }

    fn load_file_upload_job(
        &mut self,
        job_id: &str,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        measure_store_call!();
        load_file_upload_job_from_connection(&self.connection, job_id)
    }

    fn list_file_upload_jobs(&mut self) -> Result<Vec<StoredFileUploadJob>, StoreError> {
        measure_store_call!();
        list_file_upload_jobs_from_connection(&self.connection)
    }

    fn list_due_file_upload_job_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        crate::list_due_file_upload_job_ids_from_connection(&self.connection, now_unix_ms)
    }

    fn upsert_file_manifest_tombstone(
        &mut self,
        tombstone: NewFileManifestTombstone,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        measure_store_call!();
        upsert_file_manifest_tombstone_to_connection(&mut self.connection, tombstone)
    }

    fn load_file_manifest_tombstone(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
        measure_store_call!();
        load_file_manifest_tombstone_from_connection(&self.connection, file_id)
    }

    fn list_due_file_manifest_tombstone_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        crate::list_due_file_manifest_tombstone_ids_from_connection(&self.connection, now_unix_ms)
    }

    fn list_file_manifest_tombstones(
        &mut self,
    ) -> Result<Vec<StoredFileManifestTombstone>, StoreError> {
        measure_store_call!();
        list_file_manifest_tombstones_from_connection(&self.connection)
    }

    fn remove_file_manifest_state_for_tombstone(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        remove_file_manifest_state_for_tombstone_from_connection(&mut self.connection, file_id)
    }

    fn hide_file_manifest_for_pending_permanent_delete(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        hide_file_manifest_for_pending_permanent_delete_from_connection(
            &mut self.connection,
            file_id,
        )
    }
}
