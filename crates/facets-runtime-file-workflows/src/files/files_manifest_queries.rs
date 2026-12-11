use crate::{
    FileAssociatedProjectSummary, FileAuthorityContext, FilesAuthorityError, FilesRuntimeError,
    QueryProjectFilesRequest, QuerySpaceFilesRequest,
};
use facets_store::{
    FileMaterializationState, FileUploadJobState, NewFileManifestTombstone, StoreError,
    StoredFileEncryptionFrame, StoredFileManifestRow, StoredFileManifestTombstone,
    StoredFileProjectAssociation, StoredFileUploadJob,
};
#[cfg(any(test, feature = "test-support"))]
use facets_store::{NewFileEncryptionFrame, NewFileManifestRow};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use super::file_upload_scheduler::FileUploadActivity;
use super::{
    store::FilesStoreGuard, FileAction, FileActionCaller, FileManifestSummary,
    FileUploadDurabilityState, FilesRuntime,
};

pub(crate) struct FileManifestReadContext {
    space_id: facets_sync::SpaceId,
    scope_id: facets_sync::ScopeId,
    actor: Option<(String, FileActionCaller)>,
}

impl FileManifestReadContext {
    pub(crate) fn active(context: &FileAuthorityContext) -> Self {
        Self {
            space_id: context.grant().space_id.clone(),
            scope_id: context.grant().scope_id.clone(),
            actor: Some((
                context.binding().account_id.clone(),
                context.file_action_caller(&context.binding().account_id),
            )),
        }
    }

    pub(crate) fn removed(
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    ) -> Self {
        Self {
            space_id: grant.space_id.clone(),
            scope_id: grant.scope_id.clone(),
            actor: None,
        }
    }

    fn file_action_caller(&self, manifest: &StoredFileManifestRow) -> FileActionCaller {
        match &self.actor {
            Some((account_id, caller)) => FileActionCaller {
                is_uploader: *account_id == manifest.delete_authority_account_id,
                ..*caller
            },
            None => FileActionCaller {
                can_publish: false,
                can_permanently_delete_files: false,
                is_uploader: false,
            },
        }
    }
}

impl FilesRuntime {
    pub(crate) fn query_project_files(
        &self,
        request: QueryProjectFilesRequest,
        context: &FileManifestReadContext,
    ) -> Result<Vec<FileManifestSummary>, FilesRuntimeError> {
        ensure_context_matches_space(context, &request.space_id)?;

        let mut store = self.store.files_store_handle_lock()?;
        if store
            .load_host_project_in_space(&request.space_id, &request.project_id)?
            .is_none()
        {
            return Ok(Vec::new());
        }
        let manifest_rows =
            store.list_project_file_manifest_rows(&request.space_id, &request.project_id)?;
        let upload_jobs = store.list_file_upload_jobs()?;
        let mut summaries = Vec::new();
        for manifest in manifest_rows {
            ensure_context_matches_manifest(context, &manifest)?;
            let upload_job = upload_job_for_manifest(&manifest, &upload_jobs);
            if upload_job.is_some_and(super::delegation::upload_job_is_withdrawn) {
                continue;
            }
            let Some(metadata) = store.load_file_metadata(&manifest.file_id)? else {
                continue;
            };
            summaries.push(build_file_manifest_summary(
                &mut store,
                &manifest,
                context.file_action_caller(&manifest),
                metadata.materialization_state,
                upload_job,
                self.upload_scheduler.activity_for_file(&manifest.file_id),
                &self.store,
            )?);
        }
        Ok(summaries)
    }

    pub(crate) fn query_space_files(
        &self,
        request: QuerySpaceFilesRequest,
        context: &FileManifestReadContext,
    ) -> Result<Vec<FileManifestSummary>, FilesRuntimeError> {
        ensure_context_matches_space(context, &request.space_id)?;

        let mut store = self.store.files_store_handle_lock()?;
        let manifest_rows = store.list_space_file_manifest_rows(&request.space_id)?;
        let upload_jobs = store.list_file_upload_jobs()?;
        let mut summaries = Vec::new();
        for manifest in manifest_rows {
            ensure_context_matches_manifest(context, &manifest)?;
            let upload_job = upload_job_for_manifest(&manifest, &upload_jobs);
            if upload_job.is_some_and(super::delegation::upload_job_is_withdrawn) {
                continue;
            }
            let Some(metadata) = store.load_file_metadata(&manifest.file_id)? else {
                continue;
            };
            summaries.push(build_file_manifest_summary(
                &mut store,
                &manifest,
                context.file_action_caller(&manifest),
                metadata.materialization_state,
                upload_job,
                self.upload_scheduler.activity_for_file(&manifest.file_id),
                &self.store,
            )?);
        }
        Ok(summaries)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_manifest_row(
        &self,
        row: NewFileManifestRow,
    ) -> Result<StoredFileManifestRow, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .upsert_file_manifest_row(row)
            .map_err(FilesRuntimeError::from)
    }

    pub fn load_file_manifest_row(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestRow>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_manifest_row(file_id)
            .map_err(FilesRuntimeError::from)
    }

    pub fn list_file_manifest_rows(&self) -> Result<Vec<StoredFileManifestRow>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_manifest_rows()
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn replace_file_encryption_frames(
        &self,
        file_id: &str,
        revision_id: &str,
        rows: Vec<NewFileEncryptionFrame>,
    ) -> Result<Vec<StoredFileEncryptionFrame>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .replace_file_encryption_frames(
                file_id,
                revision_id,
                facets_store::FileRevisionRendition::Original,
                rows,
            )
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_load_file_encryption_frame(
        &self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
        frame_index: u64,
    ) -> Result<Option<StoredFileEncryptionFrame>, FilesRuntimeError> {
        self.load_file_encryption_frame(file_id, revision_id, rendition, frame_index)
    }

    pub(crate) fn load_file_encryption_frame(
        &self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
        frame_index: u64,
    ) -> Result<Option<StoredFileEncryptionFrame>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_encryption_frame(file_id, revision_id, rendition, frame_index)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_content_key(
        &self,
        key: facets_store::NewFileContentKey,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .upsert_file_content_key(key)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn load_file_content_key(
        &self,
        file_id: &str,
        revision_id: &str,
    ) -> Result<Option<facets_crypto::FileContentKey>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_content_key(file_id, revision_id)
            .map_err(FilesRuntimeError::from)
    }

    pub fn list_due_file_upload_job_ids(
        &self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_due_file_upload_job_ids(now_unix_ms)
            .map_err(FilesRuntimeError::from)
    }

    pub fn list_file_upload_jobs(&self) -> Result<Vec<StoredFileUploadJob>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_upload_jobs()
            .map_err(FilesRuntimeError::from)
    }

    pub fn upload_progress_percent(&self, upload_job: &StoredFileUploadJob) -> Option<u8> {
        if upload_job.rendition != facets_store::FileRevisionRendition::Original {
            return None;
        }
        upload_presentation(
            upload_state_for_job(upload_job.state),
            Some(upload_job),
            self.upload_scheduler.activity_for_file(&upload_job.file_id),
        )
        .1
    }

    pub(crate) fn load_file_upload_job(
        &self,
        job_id: &str,
    ) -> Result<Option<StoredFileUploadJob>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_upload_job(job_id)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn gate_file_ingest_abandon_if_safe(
        &self,
        file_id: &str,
        revision_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<bool, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .gate_file_ingest_abandon_if_safe(
                file_id,
                revision_id,
                released_relay_upload_session_ids,
            )
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn upsert_file_manifest_tombstone(
        &self,
        tombstone: NewFileManifestTombstone,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .upsert_file_manifest_tombstone(tombstone)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn list_linked_file_deletion_notices(
        &self,
    ) -> Result<Vec<facets_store::StoredLinkedFileDeletionNotice>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_linked_file_deletion_notices()
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn clear_linked_file_deletion_notice(
        &self,
        notice: &facets_store::StoredLinkedFileDeletionNotice,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .clear_linked_file_deletion_notice(notice)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn load_file_manifest_tombstone(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_manifest_tombstone(file_id)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn list_file_manifest_tombstones(
        &self,
    ) -> Result<Vec<StoredFileManifestTombstone>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_manifest_tombstones()
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn remove_file_manifest_state_for_tombstone(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .remove_file_manifest_state_for_tombstone(file_id)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_file_manifest_summary(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
    ) -> Result<Option<FileManifestSummary>, FilesRuntimeError> {
        self.file_manifest_summary(file_id, context)
    }

    pub(crate) fn file_manifest_summary(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
    ) -> Result<Option<FileManifestSummary>, FilesRuntimeError> {
        let read_context = FileManifestReadContext::active(context);
        let mut store = self.store.files_store_handle_lock()?;
        let Some(manifest) = store.load_file_manifest_row(file_id)? else {
            return Ok(None);
        };
        ensure_context_matches_manifest(&read_context, &manifest)?;
        let Some(metadata) = store.load_file_metadata(file_id)? else {
            return Ok(None);
        };
        let upload_jobs = store.list_file_upload_jobs()?;
        Ok(Some(build_file_manifest_summary(
            &mut store,
            &manifest,
            read_context.file_action_caller(&manifest),
            metadata.materialization_state,
            upload_job_for_manifest(&manifest, &upload_jobs),
            self.upload_scheduler.activity_for_file(&manifest.file_id),
            &self.store,
        )?))
    }
}

impl FilesRuntime {
    pub(crate) fn ensure_file_action_permitted(
        &self,
        file_id: &str,
        action: FileAction,
        context: &FileAuthorityContext,
    ) -> Result<(), FilesRuntimeError> {
        let (manifest, upload_jobs) = {
            let mut store = self.store.files_store_handle_lock()?;
            let manifest = store
                .load_file_manifest_row(file_id)?
                .ok_or(FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_ENSURE_FILE_ACTION_PERMITTED_1,
            ))?;
            (manifest, store.list_file_upload_jobs()?)
        };
        let caller = context.file_action_caller(&manifest.delete_authority_account_id);
        let state =
            upload_state_for_manifest(&manifest, upload_job_for_manifest(&manifest, &upload_jobs));
        if state.permitted_actions(caller).contains(&action) {
            return Ok(());
        }
        if FileUploadDurabilityState::Durable
            .permitted_actions(caller)
            .contains(&action)
        {
            return Err(FilesAuthorityError::RuntimeUnavailable(
                crate::SyncGateRefusal::FileUploadUnfinished,
            )
            .into());
        }
        Err(FilesAuthorityError::InvalidFileAuthority.into())
    }
}

fn ensure_context_matches_space(
    context: &FileManifestReadContext,
    space_id: &facets_sync::SpaceId,
) -> Result<(), FilesRuntimeError> {
    if context.space_id != *space_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

fn ensure_context_matches_manifest(
    context: &FileManifestReadContext,
    manifest: &StoredFileManifestRow,
) -> Result<(), FilesRuntimeError> {
    if context.space_id != manifest.space_id || context.scope_id != manifest.scope_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

fn build_file_manifest_summary(
    store: &mut FilesStoreGuard<'_>,
    manifest: &StoredFileManifestRow,
    caller: FileActionCaller,
    materialization_state: FileMaterializationState,
    upload_job: Option<&StoredFileUploadJob>,
    upload_activity: Option<FileUploadActivity>,
    diagnostics: &super::store::FilesStoreHandle,
) -> Result<FileManifestSummary, StoreError> {
    let durable_upload_state = upload_state_for_manifest(manifest, upload_job);
    let (upload_state, upload_progress_percent) =
        upload_presentation(durable_upload_state, upload_job, upload_activity);
    let origin_project_id = match manifest.origin_project_id.as_deref() {
        Some(project_id) => store
            .load_host_project_in_space(&manifest.space_id, project_id)?
            .map(|project| project.project_id),
        None => None,
    };
    let associations = store.list_file_project_associations(&manifest.file_id)?;
    let associated_projects =
        associated_project_summaries(store, &manifest.space_id, &associations)?;
    Ok(FileManifestSummary {
        file_id: manifest.file_id.clone(),
        space_id: manifest.space_id.clone(),
        origin_project_id,
        associated_project_ids: associated_projects
            .iter()
            .map(|project| project.project_id.clone())
            .collect(),
        associated_projects,
        parent_folder_id: manifest.parent_folder_id.clone(),
        permitted_actions: {
            let mut actions = durable_upload_state.permitted_actions(caller);
            if actions.contains(&FileAction::ShareLink)
                && super::preview_policy::manifest_offers_share_view(manifest)
            {
                actions.push(FileAction::ShareView);
            }
            actions
        },
        revision_id: manifest.revision_id.clone(),
        display_name: manifest.display_name.clone(),
        declared_media_type: manifest.declared_media_type.clone(),
        extension_hint: manifest.extension_hint.clone(),
        plaintext_size_bytes: manifest.plaintext_size_bytes,
        materialization_state,
        upload_state,
        upload_progress_percent,
        upload_waits_for_storage: upload_state == FileUploadDurabilityState::Retryable
            && upload_job.is_some_and(|job| {
                job.last_failure.as_deref()
                    == Some(FilesRuntimeError::QuotaDenied.persisted_reason().as_str())
            }),
        upload_state_generation: upload_job.map(|job| job.updated_at_unix_ms),
        updated_at: format_unix_ms_as_rfc3339(manifest.updated_at_unix_ms, diagnostics),
    })
}

pub(super) fn associated_project_summaries(
    store: &mut FilesStoreGuard<'_>,
    space_id: &facets_sync::SpaceId,
    associations: &[StoredFileProjectAssociation],
) -> Result<Vec<FileAssociatedProjectSummary>, StoreError> {
    let mut summaries = Vec::new();
    for association in associations {
        if let Some(project) =
            store.load_host_project_in_space(space_id, &association.project_id)?
        {
            summaries.push(FileAssociatedProjectSummary {
                project_id: project.project_id,
                name: project.display_name,
            });
        }
    }
    Ok(summaries)
}

fn upload_job_for_manifest<'a>(
    manifest: &StoredFileManifestRow,
    upload_jobs: &'a [StoredFileUploadJob],
) -> Option<&'a StoredFileUploadJob> {
    upload_jobs.iter().find(|job| {
        job.file_id == manifest.file_id
            && job.revision_id == manifest.revision_id
            && job.rendition == facets_store::FileRevisionRendition::Original
    })
}

fn upload_state_for_manifest(
    manifest: &StoredFileManifestRow,
    upload_job: Option<&StoredFileUploadJob>,
) -> FileUploadDurabilityState {
    match upload_job {
        Some(job) => upload_state_for_job(job.state),
        None if manifest.revision_object_id.is_none() => FileUploadDurabilityState::Uploading,
        None => FileUploadDurabilityState::Durable,
    }
}

fn upload_state_for_job(state: FileUploadJobState) -> FileUploadDurabilityState {
    match state {
        FileUploadJobState::PendingQuotaReservation => FileUploadDurabilityState::Pending,
        FileUploadJobState::Uploading => FileUploadDurabilityState::Uploading,
        FileUploadJobState::Finalizing => FileUploadDurabilityState::Finalizing,
        FileUploadJobState::Completed => FileUploadDurabilityState::Durable,
        FileUploadJobState::FailedRetryable => FileUploadDurabilityState::Retryable,
        FileUploadJobState::FailedClosed => FileUploadDurabilityState::FailedClosed,
    }
}

fn upload_presentation(
    durable_upload_state: FileUploadDurabilityState,
    upload_job: Option<&StoredFileUploadJob>,
    upload_activity: Option<FileUploadActivity>,
) -> (FileUploadDurabilityState, Option<u8>) {
    let unfinished = matches!(
        durable_upload_state,
        FileUploadDurabilityState::Pending
            | FileUploadDurabilityState::Uploading
            | FileUploadDurabilityState::Finalizing
            | FileUploadDurabilityState::Retryable
    );
    if !unfinished || upload_job.is_none() {
        return (durable_upload_state, None);
    }
    match upload_activity {
        Some(_) if durable_upload_state == FileUploadDurabilityState::Finalizing => {
            (FileUploadDurabilityState::Finalizing, None)
        }
        Some(FileUploadActivity::Transferring { percent }) => {
            (FileUploadDurabilityState::Uploading, Some(percent))
        }
        Some(FileUploadActivity::Waiting) => (FileUploadDurabilityState::Pending, None),
        None => {
            let retry_scheduled = upload_job
                .and_then(|job| job.next_retry_after_unix_ms)
                .zip(facets_clock_entropy::positive_unix_time_ms())
                .is_some_and(|(retry_at, now)| retry_at > now);
            if durable_upload_state == FileUploadDurabilityState::Retryable && retry_scheduled {
                (FileUploadDurabilityState::Retryable, None)
            } else {
                (FileUploadDurabilityState::Pending, None)
            }
        }
    }
}

fn format_unix_ms_as_rfc3339(value: u64, diagnostics: &super::store::FilesStoreHandle) -> String {
    let unix_nanos = value.saturating_mul(1_000_000).min(i128::MAX as u64) as i128;
    OffsetDateTime::from_unix_timestamp_nanos(unix_nanos)
        .map_or_else(|time::error::ComponentRange { .. }| None, Some)
        .and_then(|datetime| datetime.format(&Rfc3339).map_or_else(|diagnostic_discard_error| { diagnostics.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT, if matches!(&diagnostic_discard_error, time::error::Format::InsufficientTypeInformation { .. }) { crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_INSUFFICIENT_INFORMATION } else if matches!(&diagnostic_discard_error, time::error::Format::InvalidComponent(..)) { crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_INVALID_COMPONENT } else if matches!(&diagnostic_discard_error, time::error::Format::ComponentRange(..)) { crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_COMPONENT_RANGE } else if matches!(&diagnostic_discard_error, time::error::Format::StdIo(..)) { crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_IO } else { crate::RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_OTHER }); None }, Some))
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
}
