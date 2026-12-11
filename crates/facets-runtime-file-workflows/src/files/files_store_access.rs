#[cfg(any(test, feature = "test-support"))]
use facets_store::NewFileManifestRow;
use facets_store::{
    FileAuthorityState, FileSearchRow, FileSearchRowCount, FileUploadJobState,
    NewFileAccessSession, NewFileAuthorityRecord, NewFileIngestBundle, NewFileManifestTombstone,
    NewFileMaterializationJournal, NewFileMetadata, NewFileTreeBaselineAdoption,
    NewFileTreeFileNodeMapping, NewFileTreeNode, NewFileTreeObjectBinding, NewFileTreeOperation,
    NewFileUploadJob, NewOpaqueUpdate, NewRemoteFilesIndexProjection, NewSyncOutboxItem,
    ReceivedMlsApplicationOutcome, ReceivedMlsApplicationState, SignedProviderCleanupRequest,
    SpaceGrantState, StoreError, StoredFileAccessSession, StoredFileAuthorityRecord,
    StoredFileEncryptionFrame, StoredFileFolderNode, StoredFileManifestRow,
    StoredFileManifestTombstone, StoredFileMaterializationJournal, StoredFileMetadata,
    StoredFileProjectAssociation, StoredFileRestoreRecord, StoredFileTreeFileNodeMapping,
    StoredFileTreeNode, StoredFileTreeOperation, StoredFileTreeSnapshot, StoredFileUploadJob,
    StoredHostProjectStructureRecord, StoredSpaceAuthorityRecord, StoredSyncAuthorityState,
};

use crate::LocalStoreHandle;

#[derive(Clone)]
pub struct FilesStoreHandle {
    shared: LocalStoreHandle,
    diagnostics: std::sync::Arc<facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
}

pub(super) struct FilesStoreGuard<'a> {
    store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'a>,
    diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
}

impl FilesStoreHandle {
    pub fn new(
        shared: LocalStoreHandle,
        diagnostics: std::sync::Arc<facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
    ) -> Self {
        Self {
            shared,
            diagnostics,
        }
    }

    pub(super) fn diagnostics(&self) -> &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder{
        &self.diagnostics
    }

    pub(super) fn record_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        context: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics
            .record_runtime_local_cause(stage, context, cause, false);
    }

    pub(super) fn files_store_handle_lock(&self) -> Result<FilesStoreGuard<'_>, StoreError> {
        self.shared
            .main_store_handle_lock_or_record_failure(&self.diagnostics)
            .map(|store| FilesStoreGuard {
                store,
                diagnostics: &self.diagnostics,
            })
            .map_err(|error| {
                self.diagnostics.record_main_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })
    }
}

impl FilesStoreGuard<'_> {
    fn recorded<T>(&self, result: Result<T, StoreError>) -> Result<T, StoreError> {
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    fn recorded_provider_cleanup<T>(&self, result: Result<T, StoreError>) -> Result<T, StoreError> {
        self.recorded(result.inspect_err(|error| {
            if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                if *cause != facets_store::StoreFileMaterializationCause::Direct {
                    self.diagnostics.record_runtime_local_failure(
                        "provider-cleanup",
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                error,
                            );
                            facets_runtime_foundation::runtime_sync_store_error_class(error)
                        },
                        false,
                    );
                }
            }
        }))
    }

    pub(super) fn held_store(&mut self) -> &mut dyn facets_runtime_foundation::LocalRuntimeStore {
        self.store.as_mut()
    }

    pub(super) fn load_native_local_update_publication(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        local_update_sequence: u64,
    ) -> Result<Option<facets_store::SyncOutboxLocalUpdatePublication>, StoreError> {
        let result = self.store.load_native_local_update_publication(
            scope_id,
            stream_id,
            local_update_sequence,
        );
        self.recorded(result)
    }

    pub(super) fn load_provider_cleanup_tombstone(
        &mut self,
        tombstone_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
        let result = self.store.load_provider_cleanup_tombstone(tombstone_id);
        self.recorded_provider_cleanup(result)
    }
    pub(super) fn save_tombstone_object_cleanup_request(
        &mut self,
        tombstone_id: &str,
        rendition: facets_store::FileRevisionRendition,
        request: SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        let result =
            self.store
                .save_tombstone_object_cleanup_request(tombstone_id, rendition, request);
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn complete_tombstone_object_cleanup(
        &mut self,
        tombstone_id: &str,
        rendition: facets_store::FileRevisionRendition,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        let result = self
            .store
            .complete_tombstone_object_cleanup(tombstone_id, rendition);
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn save_tombstone_cleanup_request(
        &mut self,
        tombstone_id: &str,
        request: SignedProviderCleanupRequest,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        let result = self
            .store
            .save_tombstone_cleanup_request(tombstone_id, request);
        self.recorded_provider_cleanup(result)
    }
    pub(super) fn load_space_authority_record(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError> {
        let result = self.store.load_space_authority_record(space_id);
        self.recorded(result)
    }
    pub(super) fn space_grant_is_revoked(
        &mut self,
        vault_id: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, StoreError> {
        let result = (|| {
            Ok(self
                .store
                .load_space_grant_record(vault_id, scope_id, stream_id)?
                .is_some_and(|grant| grant.grant_state == SpaceGrantState::Revoked))
        })();
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn adopt_join_bundle_file_tree_baseline(
        &mut self,
        adoption: NewFileTreeBaselineAdoption,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
        let result = self.store.adopt_join_bundle_file_tree_baseline(adoption);
        self.recorded(result)
    }

    pub(super) fn commit_received_mls_file_tree_operation(
        &mut self,
        state: ReceivedMlsApplicationState,
        operation: NewFileTreeOperation,
        content_key: Option<facets_store::NewFileContentKey>,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
        let result =
            self.store
                .commit_received_mls_file_tree_operation(state, operation, content_key);
        self.recorded(result)
    }

    pub(super) fn append_file_tree_operation_with_sync_publish(
        &mut self,
        operation: NewFileTreeOperation,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        basis: facets_store::FileTreeWriteBasis,
    ) -> Result<facets_store::FileTreeCommit<StoredFileTreeOperation>, StoreError> {
        let result = self
            .store
            .append_file_tree_operation_with_sync_publish(operation, update, outbox_item, basis)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            });
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn create_file_ingest_bundle(
        &mut self,
        bundle: NewFileIngestBundle,
    ) -> Result<StoredFileManifestRow, StoreError> {
        let result = self.store.create_file_ingest_bundle(bundle);
        self.recorded(result)
    }

    pub(super) fn delete_file_access_session(
        &mut self,
        session_id: &str,
    ) -> Result<(), StoreError> {
        let result = self.store.delete_file_access_session(session_id);
        self.recorded(result)
    }

    pub(super) fn delete_file_materialization_journal(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError> {
        let result = self.store.delete_file_materialization_journal(file_id);
        self.recorded(result)
    }

    pub(super) fn delete_file_materialization_journal_attempt(
        &mut self,
        file_id: &str,
        attempt_id: &str,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .delete_file_materialization_journal_attempt(file_id, attempt_id);
        self.recorded(result)
    }

    pub(super) fn load_file_materialization_journal(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMaterializationJournal>, StoreError> {
        let result = self.store.load_file_materialization_journal(file_id);
        self.recorded(result)
    }

    pub(super) fn delete_file_metadata(&mut self, file_id: &str) -> Result<(), StoreError> {
        let result = self.store.delete_file_metadata(file_id);
        self.recorded(result)
    }

    pub(super) fn delete_file_restore_record(&mut self, file_id: &str) -> Result<(), StoreError> {
        let result = self.store.delete_file_restore_record(file_id);
        self.recorded(result)
    }

    pub(super) fn delete_file_search_rows_for_file_scope(
        &mut self,
        file_id: &str,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileSearchRowCount, StoreError> {
        let result = self
            .store
            .delete_file_search_rows_for_file_scope(file_id, scope_id);
        self.recorded(result)
    }

    pub(super) fn gate_file_ingest_abandon_if_safe(
        &mut self,
        file_id: &str,
        revision_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<bool, StoreError> {
        let result = self.store.gate_file_ingest_abandon_if_safe(
            file_id,
            revision_id,
            released_relay_upload_session_ids,
        );
        self.recorded(result)
    }

    pub(super) fn is_deleted_surface_stream(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, StoreError> {
        let result = self.store.is_deleted_surface_stream(scope_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn list_file_access_sessions(
        &mut self,
    ) -> Result<Vec<StoredFileAccessSession>, StoreError> {
        let result = self.store.list_file_access_sessions();
        self.recorded(result)
    }

    pub(super) fn list_file_authority_records(
        &mut self,
    ) -> Result<Vec<StoredFileAuthorityRecord>, StoreError> {
        let result = self.store.list_file_authority_records();
        self.recorded(result)
    }

    pub(super) fn list_file_manifest_rows(
        &mut self,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        let result = self.store.list_file_manifest_rows();
        self.recorded(result)
    }

    pub(super) fn list_file_manifest_tombstones(
        &mut self,
    ) -> Result<Vec<StoredFileManifestTombstone>, StoreError> {
        let result = self.store.list_file_manifest_tombstones();
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn list_file_materialization_journals(
        &mut self,
    ) -> Result<Vec<StoredFileMaterializationJournal>, StoreError> {
        let result = self.store.list_file_materialization_journals();
        self.recorded(result)
    }

    pub(super) fn list_file_metadata(&mut self) -> Result<Vec<StoredFileMetadata>, StoreError> {
        let result = self.store.list_file_metadata();
        self.recorded(result)
    }

    pub(super) fn list_file_project_associations(
        &mut self,
        file_id: &str,
    ) -> Result<Vec<StoredFileProjectAssociation>, StoreError> {
        let result = self.store.list_file_project_associations(file_id);
        self.recorded(result)
    }

    pub(super) fn list_file_tree_nodes(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredFileTreeNode>, StoreError> {
        let result = self.store.list_file_tree_nodes(space_id);
        self.recorded(result)
    }

    pub(super) fn discard_unpublished_permanent_file_delete(
        &mut self,
        discard: facets_store::UnpublishedPermanentFileDeleteDiscard,
    ) -> Result<bool, StoreError> {
        let result = self
            .store
            .discard_unpublished_permanent_file_delete(discard);
        self.recorded(result)
    }

    pub(super) fn list_file_tree_operations(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Vec<StoredFileTreeOperation>, StoreError> {
        let result = self.store.list_file_tree_operations(space_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn list_due_file_manifest_tombstone_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        let result = self.store.list_due_file_manifest_tombstone_ids(now_unix_ms);
        self.recorded(result)
    }

    pub(super) fn list_due_file_upload_job_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        let result = self.store.list_due_file_upload_job_ids(now_unix_ms);
        self.recorded(result)
    }

    pub(super) fn list_file_upload_jobs(&mut self) -> Result<Vec<StoredFileUploadJob>, StoreError> {
        let result = self.store.list_file_upload_jobs();
        self.recorded(result)
    }

    pub(super) fn list_project_file_manifest_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        let result = self
            .store
            .list_project_file_manifest_rows(space_id, project_id);
        self.recorded(result)
    }

    pub(super) fn list_space_authority_records(
        &mut self,
    ) -> Result<Vec<StoredSpaceAuthorityRecord>, StoreError> {
        let result = self.store.list_space_authority_records();
        self.recorded(result)
    }

    pub(super) fn list_space_file_manifest_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredFileManifestRow>, StoreError> {
        let result = self.store.list_space_file_manifest_rows(space_id);
        self.recorded(result)
    }

    pub(super) fn load_file_authority_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
        let result = self.store.load_file_authority_record(file_id);
        self.recorded(result)
    }

    pub(super) fn load_file_encryption_frame(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
        frame_index: u64,
    ) -> Result<Option<StoredFileEncryptionFrame>, StoreError> {
        let result =
            self.store
                .load_file_encryption_frame(file_id, revision_id, rendition, frame_index);
        self.recorded(result)
    }

    pub(super) fn file_revision_encryption_frames_exist(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
    ) -> Result<bool, StoreError> {
        let result =
            self.store
                .file_revision_encryption_frames_exist(file_id, revision_id, rendition);
        self.recorded(result)
    }

    pub(super) fn file_revision_ciphertext_size(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
    ) -> Result<Option<u64>, StoreError> {
        let result = self
            .store
            .file_revision_ciphertext_size(file_id, revision_id, rendition);
        self.recorded(result)
    }

    pub(super) fn read_file_revision_ciphertext_range(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
        ciphertext_offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, StoreError> {
        let result = self.store.read_file_revision_ciphertext_range(
            file_id,
            revision_id,
            rendition,
            ciphertext_offset_bytes,
            length_bytes,
        );
        self.recorded(result)
    }

    pub(super) fn record_file_share_link(
        &mut self,
        link: facets_store::NewFileShareLink,
    ) -> Result<(), StoreError> {
        let result = self.store.record_file_share_link(link);
        self.recorded(result)
    }

    pub(super) fn settle_file_share_create(
        &mut self,
        share_id: &str,
        expires_at_unix_seconds: Option<i64>,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .settle_file_share_create(share_id, expires_at_unix_seconds);
        self.recorded(result)
    }

    pub(super) fn load_file_share_link_secret(
        &mut self,
        share_id: &str,
    ) -> Result<Option<facets_store::StoredFileShareLinkSecret>, StoreError> {
        let result = self.store.load_file_share_link_secret(share_id);
        self.recorded(result)
    }

    pub(super) fn list_file_share_link_ids(
        &mut self,
        file_id: &str,
    ) -> Result<Vec<String>, StoreError> {
        let result = self.store.list_file_share_link_ids(file_id);
        self.recorded(result)
    }

    pub(super) fn list_file_share_revocation_targets(
        &mut self,
        scope_id: &str,
    ) -> Result<Vec<facets_store::FileShareRevocationTarget>, StoreError> {
        let result = self.store.list_file_share_revocation_targets(scope_id);
        self.recorded(result)
    }

    pub(super) fn enqueue_file_share_revocation(
        &mut self,
        client_mutation_id: &str,
        scope_id: &str,
        target: &facets_store::FileShareRevocationTarget,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .enqueue_file_share_revocation(client_mutation_id, scope_id, target);
        self.recorded(result)
    }

    pub(super) fn forget_expired_made_share_links(
        &mut self,
        now_unix_seconds: i64,
    ) -> Result<(), StoreError> {
        let result = self.store.forget_expired_made_share_links(now_unix_seconds);
        self.recorded(result)
    }

    pub(super) fn list_due_file_share_work(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<facets_store::FileShareWork>, StoreError> {
        let result = self.store.list_due_file_share_work(now_unix_ms);
        self.recorded(result)
    }

    pub(super) fn settle_file_share_work(
        &mut self,
        work: &facets_store::FileShareWork,
        next_retry_after_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .settle_file_share_work(work, next_retry_after_unix_ms);
        self.recorded(result)
    }

    pub(super) fn load_file_content_key(
        &mut self,
        file_id: &str,
        revision_id: &str,
    ) -> Result<Option<facets_crypto::FileContentKey>, StoreError> {
        let result = self.store.load_file_content_key(file_id, revision_id);
        self.recorded(result)
    }

    pub(super) fn load_file_manifest_row(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestRow>, StoreError> {
        let result = self.store.load_file_manifest_row(file_id);
        self.recorded(result)
    }

    pub(super) fn load_file_manifest_tombstone(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
        let result = self.store.load_file_manifest_tombstone(file_id);
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn record_received_file_delete(
        &mut self,
        tombstone: NewFileManifestTombstone,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        deleted_by_device_id: Option<&str>,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        let result = self.store.record_received_file_delete(
            tombstone,
            file_id,
            space_id,
            deleted_by_device_id,
        );
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn list_linked_file_deletion_notices(
        &mut self,
    ) -> Result<Vec<facets_store::StoredLinkedFileDeletionNotice>, StoreError> {
        let result = self.store.list_linked_file_deletion_notices();
        self.recorded(result)
    }

    pub(super) fn clear_linked_file_deletion_notice(
        &mut self,
        notice: &facets_store::StoredLinkedFileDeletionNotice,
    ) -> Result<(), StoreError> {
        let result = self.store.clear_linked_file_deletion_notice(notice);
        self.recorded(result)
    }

    pub(super) fn load_file_metadata(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMetadata>, StoreError> {
        let result = self.store.load_file_metadata(file_id);
        self.recorded(result)
    }

    pub(super) fn load_file_restore_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileRestoreRecord>, StoreError> {
        let result = self.store.load_file_restore_record(file_id);
        self.recorded(result)
    }

    pub(super) fn load_file_root_folder_node_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredFileFolderNode>, StoreError> {
        let result = self.store.load_file_root_folder_node_for_space(space_id);
        self.recorded(result)
    }

    pub(super) fn load_file_tree_node_for_file(
        &mut self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Option<StoredFileTreeFileNodeMapping>, StoreError> {
        let result = self.store.load_file_tree_node_for_file(space_id, file_id);
        self.recorded(result)
    }

    pub(super) fn load_file_upload_job(
        &mut self,
        job_id: &str,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        let result = self.store.load_file_upload_job(job_id);
        self.recorded(result)
    }

    pub(super) fn load_host_project_in_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<Option<StoredHostProjectStructureRecord>, StoreError> {
        let result =
            facets_store::load_host_project_in_space(&mut **self.store, space_id, project_id);
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn require_host_project_in_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<StoredHostProjectStructureRecord, StoreError> {
        let result =
            facets_store::require_host_project_in_space(&mut **self.store, space_id, project_id);
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn load_sync_accepted_cursor_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        let result = self
            .store
            .load_sync_accepted_cursor_sequence(scope_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn load_native_receive_epoch_at(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        relay_sequence: u64,
    ) -> Result<Option<u64>, StoreError> {
        let result = self
            .store
            .load_native_receive_epoch_at(scope_id, lane_id, relay_sequence);
        self.recorded(result)
    }

    pub(super) fn compact_file_tree_at_checkpoint(
        &mut self,
        snapshot: facets_store::NewFileTreeSnapshot,
        retained_operation_ids: &std::collections::BTreeSet<String>,
    ) -> Result<facets_store::StoredFileTreeSnapshot, StoreError> {
        let result = self
            .store
            .compact_file_tree_at_checkpoint(snapshot, retained_operation_ids);
        self.recorded(result)
    }

    pub(super) fn load_file_tree_write_basis(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<facets_store::FileTreeWriteBasis, StoreError> {
        let result = self.store.load_file_tree_write_basis(space_id, stream_id);
        self.recorded(result)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn head_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        let result = self.store.head_sequence(scope_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn load_latest_file_tree_snapshot(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<StoredFileTreeSnapshot>, StoreError> {
        let result = self
            .store
            .load_latest_file_tree_snapshot(space_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn load_sync_authority_state(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncAuthorityState>, StoreError> {
        let result = self.store
            .load_sync_authority_state(scope_id, stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            });
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn mark_file_upload_job_failed_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        let result = self
            .store
            .mark_file_upload_job_failed_if_current(job, expected_updated_at_unix_ms);
        self.recorded(result)
    }

    pub(super) fn release_file_upload_jobs_parked_for_failure(
        &mut self,
        parked_failure: &str,
    ) -> Result<u64, StoreError> {
        let result = self
            .store
            .release_file_upload_jobs_parked_for_failure(parked_failure);
        self.recorded(result)
    }

    pub(super) fn remove_file_manifest_state_for_tombstone(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError> {
        let result = self.store.remove_file_manifest_state_for_tombstone(file_id);
        self.recorded(result)
    }

    pub(super) fn hide_file_manifest_for_pending_permanent_delete(
        &mut self,
        file_id: &str,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .hide_file_manifest_for_pending_permanent_delete(file_id);
        self.recorded(result)
    }

    pub(super) fn stage_file_encryption_frame(
        &mut self,
        row: facets_store::NewFileEncryptionFrame,
    ) -> Result<(), StoreError> {
        let result = self.store.stage_file_encryption_frame(row);
        self.recorded(result)
    }

    pub(super) fn discard_staged_file_encryption_frames(
        &mut self,
        staging_id: &str,
    ) -> Result<(), StoreError> {
        let result = self.store.discard_staged_file_encryption_frames(staging_id);
        self.recorded(result)
    }

    pub(super) fn discard_abandoned_file_ingest_staging(&mut self) -> Result<(), StoreError> {
        let result = self.store.discard_abandoned_file_ingest_staging();
        self.recorded(result)
    }

    pub(super) fn replace_file_encryption_frames(
        &mut self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
        rows: Vec<facets_store::NewFileEncryptionFrame>,
    ) -> Result<Vec<StoredFileEncryptionFrame>, StoreError> {
        let result =
            self.store
                .replace_file_encryption_frames(file_id, revision_id, rendition, rows);
        self.recorded(result)
    }

    pub(super) fn replace_file_search_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError> {
        let result = self.store.replace_file_search_rows(space_id, rows);
        self.recorded(result)
    }

    pub(super) fn replace_file_search_rows_for_file(
        &mut self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError> {
        let result = self
            .store
            .replace_file_search_rows_for_file(space_id, file_id, rows);
        self.recorded(result)
    }

    pub(super) fn load_file_tree_projection_source(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<facets_store::FileTreeProjectionSource, StoreError> {
        let result = self
            .store
            .load_file_tree_projection_source(space_id, stream_id);
        self.recorded(result)
    }

    pub(super) fn replace_file_tree_projection_at_revision(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        operations_revision: i64,
        files_index: &[NewRemoteFilesIndexProjection],
        projected_nodes: Vec<NewFileTreeNode>,
        file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
        retained_node_ids: &[String],
    ) -> Result<bool, StoreError> {
        let result = self.store.replace_file_tree_projection_at_revision(
            space_id,
            stream_id,
            operations_revision,
            files_index,
            projected_nodes,
            file_node_mappings,
            retained_node_ids,
        );
        self.recorded(result)
    }

    pub(super) fn update_file_upload_job_if_current(
        &mut self,
        job: NewFileUploadJob,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        let result = self.store.update_file_upload_job_if_current(
            job,
            expected_state,
            expected_updated_at_unix_ms,
        );
        self.recorded(result)
    }

    pub(super) fn reset_closed_file_upload_session_if_current(
        &mut self,
        job_id: &str,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, StoreError> {
        let result = self.store.reset_closed_file_upload_session_if_current(
            job_id,
            expected_state,
            expected_updated_at_unix_ms,
        );
        self.recorded(result)
    }

    pub(super) fn complete_file_upload_with_object_binding(
        &mut self,
        job: NewFileUploadJob,
        revision_object_id: &str,
        expected_state: FileUploadJobState,
        expected_updated_at_unix_ms: u64,
        binding: Option<NewFileTreeObjectBinding>,
    ) -> Result<facets_store::FileTreeCommit<Option<StoredFileUploadJob>>, StoreError> {
        let result = self
            .store
            .complete_file_upload_with_object_binding(
                job,
                revision_object_id,
                expected_state,
                expected_updated_at_unix_ms,
                binding,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            });
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn update_file_authority_record_if_current(
        &mut self,
        record: NewFileAuthorityRecord,
        expected_state: FileAuthorityState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
        let result = self.store.update_file_authority_record_if_current(
            record,
            expected_state,
            expected_updated_at_unix_ms,
        );
        self.recorded(result)
    }

    pub(super) fn upsert_file_access_session(
        &mut self,
        session: NewFileAccessSession,
    ) -> Result<StoredFileAccessSession, StoreError> {
        let result = self.store.upsert_file_access_session(session);
        self.recorded(result)
    }

    pub(super) fn upsert_file_authority_record(
        &mut self,
        record: NewFileAuthorityRecord,
    ) -> Result<StoredFileAuthorityRecord, StoreError> {
        let result = self.store.upsert_file_authority_record(record);
        self.recorded(result)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn upsert_file_content_key(
        &mut self,
        key: facets_store::NewFileContentKey,
    ) -> Result<(), StoreError> {
        let result = self.store.upsert_file_content_key(key);
        self.recorded(result)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn upsert_file_manifest_row(
        &mut self,
        row: NewFileManifestRow,
    ) -> Result<StoredFileManifestRow, StoreError> {
        let result = self.store.upsert_file_manifest_row(row);
        self.recorded(result)
    }

    pub(super) fn upsert_file_manifest_tombstone(
        &mut self,
        tombstone: NewFileManifestTombstone,
    ) -> Result<StoredFileManifestTombstone, StoreError> {
        let result = self.store.upsert_file_manifest_tombstone(tombstone);
        self.recorded_provider_cleanup(result)
    }

    pub(super) fn upsert_file_materialization_journal(
        &mut self,
        journal: NewFileMaterializationJournal,
    ) -> Result<StoredFileMaterializationJournal, StoreError> {
        let result = self.store.upsert_file_materialization_journal(journal);
        self.recorded(result)
    }

    pub(super) fn upsert_file_metadata(
        &mut self,
        metadata: NewFileMetadata,
    ) -> Result<StoredFileMetadata, StoreError> {
        let result = self.store.upsert_file_metadata(metadata);
        self.recorded(result)
    }

    pub(super) fn upsert_projected_file_tree_node(
        &mut self,
        node: NewFileTreeNode,
    ) -> Result<StoredFileTreeNode, StoreError> {
        let result = self.store.upsert_projected_file_tree_node(node);
        self.recorded(result)
    }

    pub(super) fn load_replayed_files_mutation_generation(
        &mut self,
        request: &facets_store::ShellMutationRequest,
    ) -> Result<Option<u64>, StoreError> {
        let result = crate::load_replayed_host_mutation_generation(&mut **self.store, request);
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn load_restored_file_id(
        &mut self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
    ) -> Result<Option<String>, StoreError> {
        let result = (|| {
            crate::load_replayed_host_mutation_payload::<String>(
                &mut **self.store,
                &files_restore_ledger_request(space_id, restore_identity)?,
            )
        })();
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn record_restored_file_id(
        &mut self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
        file_id: String,
    ) -> Result<u64, StoreError> {
        let result = (|| {
            crate::record_applied_host_mutation_with_payload(
                &mut **self.store,
                files_restore_ledger_request(space_id, restore_identity)?,
                Some(file_id),
            )
        })();
        result.inspect_err(|error| {
            self.diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        })
    }

    pub(super) fn record_files_mutation_entry(
        &mut self,
        entry: facets_store::NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError> {
        let result = self
            .store
            .record_host_mutation_ledger_entry(entry)
            .map(|_| ());
        self.recorded(result)
    }
}

const FILES_RESTORE_MUTATION_KIND: &str = "files.restore";

fn files_restore_ledger_request(
    space_id: &facets_sync::SpaceId,
    restore_identity: &str,
) -> Result<facets_store::ShellMutationRequest, StoreError> {
    Ok(facets_store::ShellMutationRequest::new(
        facets_store::ShellMutationScope::Space(space_id.clone()),
        crate::validate_host_client_mutation_id(&format!("restore-file-{restore_identity}"))?,
        FILES_RESTORE_MUTATION_KIND,
        serde_json::Value::Null,
    ))
}
