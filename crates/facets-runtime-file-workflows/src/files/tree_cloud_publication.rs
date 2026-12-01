use crate::files::{FilesRuntimeHost, RuntimeFiles};
use facets_store::{
    FileTreeCommit, FileTreeWriteBasis, FileUploadJobState, NewFileTreeObjectBinding,
    NewFileUploadJob, StoredFileUploadJob,
};

use crate::FilesRuntimeError;

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub(super) fn complete_file_upload_with_object_binding(
        &self,
        upload_job: StoredFileUploadJob,
        revision_object_id: &str,
    ) -> Result<StoredFileUploadJob, FilesRuntimeError> {
        let expected_state = upload_job.state;
        let expected_updated_at_unix_ms = upload_job.updated_at_unix_ms;
        let completed = NewFileUploadJob {
            job_id: upload_job.job_id,
            file_id: upload_job.file_id,
            revision_id: upload_job.revision_id,
            rendition: upload_job.rendition,
            scope_id: upload_job.scope_id,
            relay_upload_session_id: upload_job.relay_upload_session_id,
            relay_object_id: upload_job.relay_object_id,
            retry_count: upload_job.retry_count,
            next_retry_after_unix_ms: None,
            last_failure: None,
            state: FileUploadJobState::Completed,
        };
        let complete = |binding| {
            self.files
                .store
                .files_store_handle_lock()?
                .complete_file_upload_with_object_binding(
                    completed.clone(),
                    revision_object_id,
                    expected_state,
                    expected_updated_at_unix_ms,
                    binding,
                )
                .map_err(FilesRuntimeError::from)
        };
        let completion = match completed.rendition {
            facets_store::FileRevisionRendition::Preview => complete(None)?,
            facets_store::FileRevisionRendition::Original => {
                let space_id = self
                    .files
                    .file_tree_space_id_for_scope(&completed.scope_id)?;
                FileTreeCommit::Committed(self.files.commit_file_tree_write_on_current_basis(
                    &space_id,
                    |basis| {
                        complete(self.prepare_file_create_with_object_binding(
                            &completed,
                            revision_object_id,
                            basis,
                        )?)
                    },
                )?)
            }
        };
        match completion {
            FileTreeCommit::Committed(Some(job)) => Ok(job),
            FileTreeCommit::Committed(None) | FileTreeCommit::BasisMoved => Err(
                FilesRuntimeError::Authority(crate::FilesAuthorityError::RuntimeUnavailable(
                    crate::SyncGateRefusal::StaleFileUploadJob,
                )),
            ),
        }
    }

    fn prepare_file_create_with_object_binding(
        &self,
        completed: &NewFileUploadJob,
        revision_object_id: &str,
        basis: FileTreeWriteBasis,
    ) -> Result<Option<NewFileTreeObjectBinding>, FilesRuntimeError> {
        let manifest = self
            .files
            .load_file_manifest_row(&completed.file_id)?
            .filter(|manifest| manifest.revision_id == completed.revision_id)
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PREPARE_FILE_CREATE_WITH_OBJECT_BINDING_1))?;
        self.ensure_file_tree_sync_stream_ready(&manifest.space_id)?;
        let context = self
            .host
            .current_file_authority_context_for_space(&manifest.space_id)?;
        let mut file_index = super::tree_manifest_projection::build_files_index_entry(
            self.files,
            &manifest.file_id,
        )?;
        file_index.revision_object_id = Some(revision_object_id.to_string());
        let Some(mut operation) = self.files.prepare_file_create_operation(
            &manifest.space_id,
            manifest.initial_tree_parent_node_id.as_deref(),
            &manifest.display_name,
            file_index,
            &context,
        )?
        else {
            return Ok(None);
        };
        let (update, outbox_item) = self
            .prepare_file_tree_operation_publish(&mut operation)?
            .into_parts();
        operation.envelope_sequence = Some(outbox_item.authorship.envelope().lane_sequence);
        Ok(Some(NewFileTreeObjectBinding {
            operation,
            sync_publish: (update, outbox_item, basis),
        }))
    }
}
