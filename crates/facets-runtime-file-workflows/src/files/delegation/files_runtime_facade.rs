#[cfg(any(test, feature = "test-support"))]
use super::StoredFileUploadJob;
use super::{
    build_files_index_entry, default_export_root, AssociateFileWithProjectRequest,
    CreateProjectFileRequest, CreateSpaceFileRequest, FileActionReport, FileAuthorityContext,
    FileDownloadRequest, FileManifestSummary, FileMaterializationState, FilePreviewDecision,
    FileRecoveryOutcome, FilesAuthorityError, FilesOpenFlowError, FilesPreviewPolicyError,
    FilesRuntimeError, HostMutationAppliedSummary, MaterializedArtifact, MaterializedFileHandle,
    QueryProjectFilesRequest, QuerySpaceFilesRequest, RemoveFileFromProjectRequest,
    RestoreFileRequest,
};
#[cfg(any(test, feature = "test-support"))]
use super::{
    NewFileEncryptionFrame, NewFileManifestRow, NewFileManifestTombstone, StoreError,
    StoredFileAccessSession, StoredFileAuthorityRecord, StoredFileEncryptionFrame,
    StoredFileManifestTombstone, StoredFileMetadata,
};
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use facets_store::StoredFileManifestRow;
use std::io::Write;

pub fn report_files_failure(
    runtime: &RuntimeFiles<'_, impl FilesRuntimeHost + ?Sized>,
    stage: crate::RuntimeDiagnosticStage,
    failure: facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure,
) {
    runtime.diagnostics.record_runtime_local_failure(
        "files-operation",
        stage,
        failure.diagnostic_class(),
        matches!(
            failure.public_class(),
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                | crate::RuntimeDiagnosticErrorClass::CLOUD_FILE_DURABILITY_UNAVAILABLE
        ),
    );
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn write_file_plaintext_to_writer(
        &self,
        file_id: &str,
        writer: &mut dyn Write,
    ) -> Result<StoredFileManifestRow, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let manifest = self.files.load_file_manifest_row(file_id)?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_WRITE_FILE_PLAINTEXT_TO_WRITER_1,
            )
        })?;
        let context = self
            .host
            .current_file_authority_context(&manifest.scope_id)?;
        let authority_now = self.file_authority_now()?;
        self.files
            .write_file_plaintext_to_writer(&context, file_id, writer, &authority_now)
    }

    pub(super) fn refresh_file_read_models_after_create(
        &self,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
    ) {
        if let Err(error) = self.ensure_file_tree_sync_stream_ready(space_id) {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PUBLICATION,
                error.gate_failure(),
            );
        }
        if let Err(error) = self.files.repair_file_tree_projection(space_id, context) {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PROJECTION,
                error.gate_failure(),
            );
        }
        self.reconcile_space_file_search_rows(space_id);
    }

    pub fn refresh_file_read_models_for_readable_spaces(&self) {
        let grants = match self.host.persisted_active_space_grants() {
            Ok(grants) => grants,
            Err(error) => {
                report_files_failure(
                    self,
                    crate::RuntimeDiagnosticStage::FILES_TREE_PROJECTION,
                    (error.diagnostic_class()).into(),
                );
                return;
            }
        };
        let space_ids = grants
            .into_iter()
            .map(|grant| grant.space_id)
            .collect::<std::collections::BTreeSet<_>>();
        for space_id in &space_ids {
            self.refresh_space_file_read_models(space_id);
        }
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_refresh_space_file_read_models(&self, space_id: &facets_sync::SpaceId) {
        self.refresh_space_file_read_models(space_id)
    }

    pub(crate) fn refresh_space_file_read_models(&self, space_id: &facets_sync::SpaceId) {
        let repaired = self
            .host
            .current_file_authority_context_for_space(space_id)
            .map_err(FilesRuntimeError::from)
            .and_then(|context| self.files.repair_file_tree_projection(space_id, &context));
        if let Err(error) = repaired {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PROJECTION,
                error.gate_failure(),
            );
        }
        self.reconcile_space_file_search_rows(space_id);
    }

    pub(crate) fn reconcile_space_file_search_rows(&self, space_id: &facets_sync::SpaceId) {
        if let Err(error) = self.reconcile_file_search_rows_for_space(space_id) {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE,
                error.gate_failure(),
            );
        }
    }

    pub fn create_project_file(
        &self,
        request: CreateProjectFileRequest,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let space_id = request.space_id.clone();
        self.ingest_file_with_commit_authority(&space_id, true, |context, commit_authority| {
            self.files
                .create_project_file(request, context, commit_authority)
        })
    }

    pub fn create_space_file(
        &self,
        request: CreateSpaceFileRequest,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let space_id = request.space_id.clone();
        self.ingest_file_with_commit_authority(&space_id, false, |context, commit_authority| {
            self.files
                .create_space_file(request, context, commit_authority)
        })
    }

    pub fn restore_file(
        &self,
        request: RestoreFileRequest,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let space_id = request.space_id.clone();
        self.ingest_file_with_commit_authority(&space_id, false, |context, commit_authority| {
            self.files.restore_file(request, context, commit_authority)
        })
    }

    fn ingest_file_with_commit_authority(
        &self,
        space_id: &facets_sync::SpaceId,
        require_publish: bool,
        ingest: impl FnOnce(
            &FileAuthorityContext,
            crate::files::FileIngestAuthority<'_>,
        ) -> Result<FileManifestSummary, FilesRuntimeError>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let store_generation = self.authority.store_access_generation();
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        if require_publish {
            context.require_publish()?;
        }
        self.ensure_file_tree_sync_stream_ready(space_id)?;
        let mut committing = None;
        let locked_since_encryption_began = || crate::RuntimeStoreAccessError::LocalStoreNotOpen {
            state: LocalRuntimeState::Locked,
        };
        let store_access = || {
            self.authority
                .enter_store_access_in_generation(store_generation)
                .ok_or_else(|| locked_since_encryption_began().into())
        };
        let mut commit = || {
            if !self
                .authority
                .store_access_generation_is_open(store_generation)
            {
                return Err(locked_since_encryption_began().into());
            }
            self.host.ensure_local_store_open()?;
            let store_ticket = self
                .authority
                .enter_store_access_in_generation(store_generation)
                .ok_or_else(locked_since_encryption_began)?;
            let context = self
                .host
                .current_file_authority_context_for_space(space_id)?;
            if require_publish {
                context.require_publish()?;
            }
            committing = Some(store_ticket);
            Ok(context)
        };
        let summary = ingest(
            &context,
            crate::files::FileIngestAuthority {
                commit: &mut commit,
                store_access: &store_access,
            },
        )?;
        if committing.is_some() {
            if let Ok(context) = self.host.current_file_authority_context_for_space(space_id) {
                self.refresh_file_read_models_after_create(space_id, &context);
            }
        }
        Ok(summary)
    }

    pub(crate) fn file_store_access_in_current_generation(
        &self,
    ) -> impl Fn() -> Result<crate::runtime_authority::StoreAccessTicket, FilesRuntimeError> + '_
    {
        let store_generation = self.authority.store_access_generation();
        move || {
            self.authority
                .enter_store_access_in_generation(store_generation)
                .ok_or_else(|| {
                    crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Locked,
                    }
                    .into()
                })
        }
    }

    pub fn materialize_file(
        &self,
        file_id: &str,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let store_access = self.file_store_access_in_current_generation();
        self.host.ensure_local_store_open()?;
        let manifest = self.files.load_file_manifest_row(file_id)?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_RUNTIME_FILES_MATERIALIZE_FILE_1,
            )
        })?;
        let context = self
            .host
            .current_file_read_authority_context(&manifest.scope_id)?;
        self.files.materialize_file(
            file_id,
            &context,
            &store_access,
            &self.file_authority_now()?,
        )
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_abandon_failed_file_ingest_before_provider_bytes(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.abandon_failed_file_ingest_before_provider_bytes(file_id)
    }

    pub(crate) fn abandon_failed_file_ingest_before_provider_bytes(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.abandon_file_ingest_with_released_relay_sessions(file_id, &[])
    }

    pub(in crate::files) fn abandon_file_ingest_with_released_relay_sessions(
        &self,
        file_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<(), FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let scope_id = self.files.file_scope_id(file_id)?;
        self.ensure_current_file_scope_grant(&scope_id)?;
        let prepared = self
            .files
            .prepare_failed_file_ingest_abandon_before_provider_bytes(
                file_id,
                released_relay_upload_session_ids,
            )?;
        let space_id = self
            .files
            .complete_failed_file_ingest_abandon_before_provider_bytes(prepared)?;
        self.reconcile_space_file_search_rows(&space_id);
        Ok(())
    }

    pub(crate) fn ensure_file_materialized(
        &self,
        file_id: &str,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        let store_access = self.file_store_access_in_current_generation();
        self.host.ensure_local_store_open()?;
        let scope_id = match self.files.load_file_metadata(file_id)? {
            Some(metadata)
                if metadata.materialization_state == FileMaterializationState::Materialized =>
            {
                metadata.scope_id
            }
            _ => {
                self.files
                    .load_file_manifest_row(file_id)?
                    .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_RUNTIME_FILES_ENSURE_FILE_MATERIALIZED_1))?
                    .scope_id
            }
        };
        let context = self.host.current_file_read_authority_context(&scope_id)?;
        self.files.ensure_file_materialized(
            file_id,
            &context,
            &store_access,
            &self.file_authority_now()?,
        )
    }

    pub(crate) fn authorize_materialized_file_access(
        &self,
        file_id: &str,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.host
            .ensure_local_store_open()
            .map_err(|_| FilesAuthorityError::LocalStoreRequired(self.authority.state()))?;
        let scope_id = self
            .files
            .file_scope_id(file_id)
            .map_err(|error| map_local_store_authority_error(error, || self.authority.state()))?;
        let requester = self.host.file_authority_requester()?;
        let mut store = self
            .files
            .materialized_file_access_authority_hold()
            .map_err(|error| map_local_store_authority_error(error, || self.authority.state()))?;
        let context = self.host.held_store_file_authority_context(
            store.held_store(),
            &requester,
            &scope_id,
            facets_runtime_foundation::runtime_authority::FileAuthorityPurpose::Read,
        )?;
        let checked = self
            .files
            .ensure_materialized_file_access_authority_in_store(
                &mut store,
                file_id,
                &context,
                &super::super::authority::minted_in_this_hold,
            );
        drop(store);
        checked
            .map_err(|error| map_local_store_authority_error(error, || self.authority.state()))?;
        Ok(context)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_authority_record(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileAuthorityRecord>, FilesAuthorityError> {
        self.host
            .ensure_local_store_open()
            .map_err(|_| FilesAuthorityError::LocalStoreRequired(self.authority.state()))?;
        self.files
            .load_file_authority_record(file_id)
            .map_err(|error| map_local_store_authority_error(error, || self.authority.state()))
    }

    pub fn materialize_file_download(
        &self,
        request: FileDownloadRequest,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        let store_access = self.file_store_access_in_current_generation();
        let context = self.authorize_file_download_materialization(
            &request.file_id,
            &request.revision_id,
            &request.scope_id,
        )?;
        self.files.materialize_file_download(
            request,
            &context,
            &store_access,
            &self.file_authority_now()?,
        )
    }

    pub fn recover_file_materializations_during_unlock(
        &self,
        _main_store_access: &facets_runtime_foundation::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<FileRecoveryOutcome, FilesRuntimeError> {
        let outcome = self.files.recover_file_materializations()?;
        if let Some((stage, error_class)) = outcome.deferred_plaintext_cleanup {
            report_files_failure(self, stage, (error_class).into());
        }
        Ok(outcome)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn list_file_metadata(&self) -> Result<Vec<StoredFileMetadata>, FilesRuntimeError> {
        self.files.list_file_metadata()
    }

    #[cfg(any(test, feature = "test-support"))]
    #[allow(
        clippy::too_many_arguments,
        reason = "each argument is one persisted file-metadata column"
    )]
    pub fn persist_file_metadata(
        &self,
        file_id: &str,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
        declared_media_type: Option<String>,
        extension_hint: Option<String>,
        materialization_state: FileMaterializationState,
        plaintext_size_bytes: Option<u64>,
        materialization_digest_sha256: Option<String>,
        materialized_relative_path: Option<String>,
        materialization_generation: Option<u64>,
        stale_after_unix_ms: Option<u64>,
    ) -> Result<StoredFileMetadata, FilesRuntimeError> {
        self.files.persist_file_metadata(
            file_id,
            revision_id,
            scope_id,
            declared_media_type,
            extension_hint,
            materialization_state,
            plaintext_size_bytes,
            materialization_digest_sha256,
            materialized_relative_path,
            materialization_generation,
            stale_after_unix_ms,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn list_file_access_sessions(
        &self,
    ) -> Result<Vec<StoredFileAccessSession>, FilesRuntimeError> {
        self.files.list_file_access_sessions()
    }

    fn file_manifest_read_context(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<super::super::manifest_query::FileManifestReadContext, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let read_grant = self
            .host
            .current_local_space_read_grant(space_id)
            .map_err(super::super::errors::files_runtime_error_from_local_space_read)?;
        Ok(match read_grant.access_kind {
            crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ActiveMember => {
                let authority = self
                    .host
                    .current_file_authority_context_for_space(space_id)?;
                super::super::manifest_query::FileManifestReadContext::active(&authority)
            }
            crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::RemovedMember
            | crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ClosedSpace
            | crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::RevokedDevice => {
                super::super::manifest_query::FileManifestReadContext::removed(&read_grant.grant)
            }
        })
    }

    pub fn query_project_files(
        &self,
        request: QueryProjectFilesRequest,
    ) -> Result<Vec<FileManifestSummary>, FilesRuntimeError> {
        let context = self.file_manifest_read_context(&request.space_id)?;
        self.files.query_project_files(request, &context)
    }

    pub fn query_space_files(
        &self,
        request: QuerySpaceFilesRequest,
    ) -> Result<Vec<FileManifestSummary>, FilesRuntimeError> {
        let context = self.file_manifest_read_context(&request.space_id)?;
        self.files.query_space_files(request, &context)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_manifest_row(
        &self,
        row: NewFileManifestRow,
    ) -> Result<StoredFileManifestRow, FilesRuntimeError> {
        self.files.upsert_file_manifest_row(row)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_manifest_row(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestRow>, FilesRuntimeError> {
        self.files.load_file_manifest_row(file_id)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn list_file_manifest_rows(&self) -> Result<Vec<StoredFileManifestRow>, FilesRuntimeError> {
        self.files.list_file_manifest_rows()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn replace_file_encryption_frames(
        &self,
        file_id: &str,
        revision_id: &str,
        rows: Vec<NewFileEncryptionFrame>,
    ) -> Result<Vec<StoredFileEncryptionFrame>, FilesRuntimeError> {
        self.files
            .replace_file_encryption_frames(file_id, revision_id, rows)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_encryption_frames(
        &self,
        file_id: &str,
    ) -> Result<Vec<StoredFileEncryptionFrame>, FilesRuntimeError> {
        let manifest = self.files.load_file_manifest_row(file_id)?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_LOAD_FILE_ENCRYPTION_FRAMES_1,
            )
        })?;
        let mut frames = Vec::new();
        for frame_index in 0..manifest.encryption_frame_count {
            match self.files.load_file_encryption_frame(
                file_id,
                &manifest.revision_id,
                facets_store::FileRevisionRendition::Original,
                frame_index,
            )? {
                Some(frame) => frames.push(frame),
                None if frames.is_empty() => return Ok(Vec::new()),
                None => {
                    return Err(FilesRuntimeError::Store(
                        StoreError::InvalidFileMaterializationState {
                            cause: facets_store::StoreFileMaterializationCause::Direct,
                        },
                    ))
                }
            }
        }
        Ok(frames)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_content_key(
        &self,
        key: facets_store::NewFileContentKey,
    ) -> Result<(), FilesRuntimeError> {
        self.files.upsert_file_content_key(key)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_content_key(
        &self,
        file_id: &str,
        revision_id: &str,
    ) -> Result<Option<facets_crypto::FileContentKey>, FilesRuntimeError> {
        self.files.load_file_content_key(file_id, revision_id)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn list_file_upload_jobs(&self) -> Result<Vec<StoredFileUploadJob>, FilesRuntimeError> {
        self.files.list_file_upload_jobs()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_manifest_tombstone(
        &self,
        tombstone: NewFileManifestTombstone,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        self.files.upsert_file_manifest_tombstone(tombstone)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_manifest_tombstone(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileManifestTombstone>, FilesRuntimeError> {
        self.files.load_file_manifest_tombstone(file_id)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn remove_file_manifest_state_for_tombstone(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.files.remove_file_manifest_state_for_tombstone(file_id)
    }

    pub fn file_manifest_summary(
        &self,
        file_id: &str,
    ) -> Result<Option<FileManifestSummary>, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let Some(manifest) = self.files.load_file_manifest_row(file_id)? else {
            return Ok(None);
        };
        let context = self
            .host
            .current_file_authority_context_for_space(&manifest.space_id)?;
        self.files.file_manifest_summary(file_id, &context)
    }

    pub(crate) fn reconcile_file_search_rows_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let manifests = self.files.list_file_manifest_rows()?;
        let mut next_rows = Vec::new();
        for manifest in manifests {
            if manifest.space_id != *space_id {
                continue;
            }
            let context = self
                .host
                .current_file_authority_context_for_space(&manifest.space_id)?;
            next_rows.extend(
                self.files
                    .file_search_rows_for_manifest(&manifest, &context)?,
            );
        }
        self.files
            .replace_file_search_rows_for_space(space_id, next_rows)
    }

    pub(crate) fn refresh_file_search_rows_for_file(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) {
        let refreshed = self
            .file_search_rows_for_file(space_id, file_id)
            .and_then(|rows| {
                self.files
                    .replace_file_search_rows_for_file(space_id, file_id, rows)
            });
        if let Err(error) = refreshed {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE,
                error.gate_failure(),
            );
        }
    }

    fn file_search_rows_for_file(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Vec<facets_store::FileSearchRow>, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let Some(manifest) = self.files.load_file_manifest_row(file_id)? else {
            return Ok(Vec::new());
        };
        if manifest.space_id != *space_id {
            return Ok(Vec::new());
        }
        let context = self
            .host
            .current_file_authority_context_for_space(&manifest.space_id)?;
        self.files
            .file_search_rows_for_manifest(&manifest, &context)
    }

    pub(crate) fn load_replayed_files_mutation_generation(
        &self,
        request: &facets_store::ShellMutationRequest,
    ) -> Result<Option<u64>, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        self.files.load_replayed_files_mutation_generation(request)
    }

    pub fn associate_file_with_project_mutation(
        &self,
        request: AssociateFileWithProjectRequest,
    ) -> Result<HostMutationAppliedSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        self.apply_file_project_association_mutation(request, true)
    }

    pub fn remove_file_from_project_mutation(
        &self,
        request: RemoveFileFromProjectRequest,
    ) -> Result<HostMutationAppliedSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        self.apply_file_project_association_mutation(
            AssociateFileWithProjectRequest {
                space_id: request.space_id,
                project_id: request.project_id,
                file_id: request.file_id,
                client_mutation_id: request.client_mutation_id,
            },
            false,
        )
    }

    fn apply_file_project_association_mutation(
        &self,
        request: AssociateFileWithProjectRequest,
        add: bool,
    ) -> Result<HostMutationAppliedSummary, FilesRuntimeError> {
        let mutation_kind = if add {
            "files.project.associate"
        } else {
            "files.project.remove"
        };
        let ledger_request = facets_store::ShellMutationRequest::new(
            facets_store::ShellMutationScope::Space(request.space_id.clone()),
            crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
            mutation_kind,
            serde_json::json!([request.space_id, request.file_id, request.project_id]),
        );
        if let Some(generation) = self.load_replayed_files_mutation_generation(&ledger_request)? {
            return Ok(HostMutationAppliedSummary { generation });
        }
        let ledger_entry = crate::new_applied_host_mutation_entry(ledger_request)?;
        let tree_mutation_kind = if add {
            "files.tree.file.project-associate"
        } else {
            "files.tree.file.project-remove"
        };
        self.files
            .commit_file_tree_write_on_current_basis(&request.space_id, |basis| {
                self.ensure_file_tree_projection(&request.space_id)?;
                let context = self
                    .host
                    .current_file_authority_context_for_space(&request.space_id)?;
                self.files.validate_file_project_association_target(
                    &context,
                    &request.file_id,
                    &request.space_id,
                    &request.project_id,
                    if add {
                        crate::FileAction::AddToProject
                    } else {
                        crate::FileAction::RemoveFromProject
                    },
                )?;
                let projection = build_files_index_entry(self.files, &request.file_id)?;
                let projection = if add {
                    self.files.prepare_file_project_association_add_projection(
                        &request.space_id,
                        &request.file_id,
                        &request.project_id,
                        projection,
                    )?
                } else {
                    self.files
                        .prepare_file_project_association_remove_projection(
                            &request.space_id,
                            &request.file_id,
                            &request.project_id,
                            projection,
                        )?
                };
                self.project_files_index_update_into_tree(
                    &request.space_id,
                    &request.file_id,
                    &request.client_mutation_id,
                    &format!("{tree_mutation_kind}:{}", request.project_id),
                    projection,
                    basis,
                )
            })?;
        self.repair_file_tree_projection_or_report_failure(&request.space_id);
        self.reconcile_space_file_search_rows(&request.space_id);
        Ok(HostMutationAppliedSummary {
            generation: self.record_applied_files_mutation_after_commit(ledger_entry),
        })
    }

    pub fn file_preview_decision(
        &self,
        file_id: &str,
    ) -> Result<FilePreviewDecision, FilesPreviewPolicyError> {
        let result = self.file_preview_decision_inner(file_id);
        match &result {
            Ok(decision) => {
                if let Some(reason) = decision.unavailable_reason {
                    report_files_failure(
                        self,
                        crate::RuntimeDiagnosticStage::FILE_PREVIEW_POLICY,(reason).into(),
                    );
                }
            }
            Err(error) => report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILE_PREVIEW_POLICY,facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(error
                    .diagnostic_reason
                    .unwrap_or(error.error.diagnostic_class()), error.error.public_class()),
            ),
        }
        result.map_err(|error| error.error)
    }

    fn file_preview_decision_inner(
        &self,
        file_id: &str,
    ) -> Result<FilePreviewDecision, crate::files::preview_policy::DiagnosedFilesPreviewPolicyError>
    {
        self.host
            .ensure_local_store_open()
            .map_err(FilesPreviewPolicyError::from)?;
        let metadata = self.files.load_file_metadata(file_id)?.ok_or({
            FilesPreviewPolicyError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_FILE_PREVIEW_DECISION_INNER_1,
            )
        })?;
        let context = self
            .host
            .current_file_read_authority_context(&metadata.scope_id)
            .map_err(|error| FilesPreviewPolicyError::Unavailable(error.gate_failure()))?;
        let authority_now = self
            .file_authority_now()
            .map_err(|error| FilesPreviewPolicyError::Unavailable(error.gate_failure()))?;
        self.files
            .file_preview_decision(file_id, &context, &authority_now)
    }

    pub fn open_file_externally_with_user_consent(
        &self,
        file_id: &str,
    ) -> Result<FileActionReport, FilesOpenFlowError> {
        let store_access = self.file_store_access_in_current_generation();
        let result = (|| {
            let artifact = self.materialized_artifact(file_id)?;
            let _handoff = self.external_file_host_handoff()?;
            let _store_ticket = store_access()?;
            self.files.open_materialized_file_externally(artifact)
        })();
        if let Err(error) = &result {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::EXTERNAL_OPEN,
                error.gate_failure(),
            );
        }
        result
    }

    pub fn export_file(&self, file_id: &str) -> Result<FileActionReport, FilesOpenFlowError> {
        let result = self.export_file_with_resolved_default_root(file_id, default_export_root());
        if let Err(error) = &result {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILE_EXPORT,
                error.gate_failure(),
            );
        }
        result
    }

    fn export_file_with_resolved_default_root(
        &self,
        file_id: &str,
        export_root: Result<std::path::PathBuf, FilesOpenFlowError>,
    ) -> Result<FileActionReport, FilesOpenFlowError> {
        let store_access = self.file_store_access_in_current_generation();
        let export_root = export_root?;
        let artifact = self.materialized_artifact(file_id)?;
        let _handoff = self.external_file_host_handoff()?;
        let _store_ticket = store_access()?;
        self.files
            .export_materialized_file_to_directory(artifact, &export_root)
    }

    fn external_file_host_handoff(
        &self,
    ) -> Result<crate::NativeHostHandoffLease<'a>, FilesOpenFlowError> {
        self.host
            .host_handoff()
            .ok_or(FilesOpenFlowError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN.into(),
            ))
    }

    pub(crate) fn materialized_artifact(
        &self,
        file_id: &str,
    ) -> Result<MaterializedArtifact, FilesOpenFlowError> {
        self.authorize_materialized_file_access(file_id)
            .map_err(|error| FilesOpenFlowError::Unavailable(error.gate_failure()))?;
        let materialized = match self.ensure_file_materialized(file_id) {
            Ok(materialized) => materialized,
            Err(local_error) => {
                match self.materialize_file_against_configured_relay_if_available(file_id) {
                    Ok(true) => self.ensure_file_materialized(file_id)?,
                    Ok(false) => return Err(local_error.into()),
                    Err(remote_error) => return Err(remote_error.into()),
                }
            }
        };
        let decision = self.file_preview_decision(file_id)?;
        if let Some(reason) = decision.unavailable_reason {
            return Err(FilesOpenFlowError::Unavailable(reason.into()));
        }
        self.host.ensure_local_store_open()?;
        self.files
            .materialized_artifact_from_handle(file_id, materialized, decision)
    }
}

fn map_local_store_authority_error(
    error: FilesAuthorityError,
    state: impl FnOnce() -> LocalRuntimeState,
) -> FilesAuthorityError {
    match error {
        FilesAuthorityError::LocalStoreRequired(_) => {
            FilesAuthorityError::LocalStoreRequired(state())
        }
        other => other,
    }
}
