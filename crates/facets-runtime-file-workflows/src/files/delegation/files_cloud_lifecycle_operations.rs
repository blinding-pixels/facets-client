use super::super::file_upload_scheduler::{FileUploadClaim, FileUploadClaimAttempt};
use super::super::{
    broker_client::{
        should_preserve_file_job_state, upload_clock_now_unix_ms, upload_failure_is_retryable,
    },
    files_runtime_error_from_cloud_relay_config_error,
    object_broker_transport::ObjectBrokerClient,
    revision_delete::is_retryable_revision_delete_error,
};
use super::{
    FileAuthorityContext, FileAuthorityState, FilesAuthorityError, FilesRuntimeError,
    HostMutationAppliedSummary, MaterializedFileHandle, StoredFileUploadJob,
};
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::{
    DeleteConfirmationSummary, DeleteFilePermanentlyRequest, FileDeleteDrainReport,
    FileTransferCompletion, FileTransferCompletionKind, FileUploadDrainReport,
    FileUploadDurabilityState, PrepareDeleteRequest, RuntimeCloudSessionFenceVerifier,
    WithdrawFileUploadRequest,
};
use facets_store::{FileUploadJobState, StoreError};
use facets_sync::RelayClientConfig;

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn drain_pending_file_uploads_against_configured_relay(
        &self,
        clock: &crate::FileUploadClock,
    ) -> Result<FileUploadDrainReport, FilesRuntimeError> {
        let store_generation = self.authority.store_access_generation();
        let Some(store_ticket) = self
            .authority
            .enter_store_access_in_generation(store_generation)
        else {
            return Ok(FileUploadDrainReport::default());
        };
        self.host.ensure_local_store_open()?;
        if !self
            .files
            .list_file_upload_jobs()?
            .iter()
            .any(|job| upload_job_is_unfinished(job) || upload_job_is_withdrawn(job))
        {
            return Ok(FileUploadDrainReport::default());
        }
        let prepared = (|| {
            let configured = self
                .host
                .configured_cloud_relay_config_for_sync_context()
                .map_err(|error| files_runtime_error_from_cloud_relay_config_error(error,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_AGAINST_CONFIGURED_RELAY_1))?;
            self.require_remote_file_authority()?;
            let client = ObjectBrokerClient::new(configured.relay_config.clone())?;
            Ok((configured, client))
        })();
        let (configured, client) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.files
                    .defer_due_upload_jobs(upload_clock_now_unix_ms(clock)?)?;
                return Err(error);
            }
        };
        drop(store_ticket);
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        self.drain_pending_file_uploads_with_broker(
            &client,
            Some(&verifier),
            Some(&configured.cloud_session_fence),
            clock,
        )
    }

    pub fn recover_file_upload_jobs_after_unlock(&self) -> Result<(), FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        self.files.recover_file_upload_jobs()?;
        Ok(())
    }

    pub fn recover_and_drain_file_upload_jobs_with_relay_config(
        &self,
        config: RelayClientConfig,
    ) -> Result<FileUploadDrainReport, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        self.files.recover_file_upload_jobs()?;
        self.drain_pending_file_uploads_with_relay_config(
            config,
            &facets_sync::positive_unix_time_ms,
        )
    }

    pub fn drain_pending_file_uploads_with_relay_config(
        &self,
        config: RelayClientConfig,
        clock: &crate::FileUploadClock,
    ) -> Result<FileUploadDrainReport, FilesRuntimeError> {
        self.require_remote_file_authority()?;
        let client = ObjectBrokerClient::new(config)?;
        self.drain_pending_file_uploads_with_broker(&client, None, None, clock)
    }

    fn drain_pending_file_uploads_with_broker(
        &self,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        cloud_session_fence: Option<&crate::RuntimeCloudSessionRequestFence>,
        clock: &crate::FileUploadClock,
    ) -> Result<FileUploadDrainReport, FilesRuntimeError> {
        self.release_withdrawn_file_uploads(client);
        drain_file_upload_jobs(
            self.files,
            &self.authority.store_access_gate(),
            clock,
            |job, claim| {
                let result = self
                    .upload_file_job_with_authority(client, job, cloud_session_verifier, claim)
                    .map(|space_id| {
                        if let Ok(_store_ticket) =
                            super::super::broker_client::upload_store_ticket(claim,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_WITH_BROKER_UPLOAD_STORE_TICKET_1)
                        {
                            self.reconcile_space_file_search_rows(&space_id);
                        }
                    });
                if let Err(error) = &result {
                    self.invalidate_rejected_file_cloud_session(error, cloud_session_fence);
                }
                result
            },
            |error, retryable| self.record_upload_attempt_failure(error, retryable),
        )
    }

    fn record_upload_attempt_failure(&self, error: &FilesRuntimeError, retryable: bool) {
        self.host
            .record_file_upload_failure(error.diagnostic_class(), retryable);
    }

    fn release_withdrawn_file_uploads(&self, client: &ObjectBrokerClient) {
        let store_generation = self.authority.store_access_generation();
        let jobs = {
            let Some(_store_ticket) = self
                .authority
                .enter_store_access_in_generation(store_generation)
            else {
                return;
            };
            let Ok(jobs) = self.files.list_file_upload_jobs() else {
                return;
            };
            jobs
        };
        let withdrawn_file_ids = jobs
            .iter()
            .filter(|job| upload_job_is_withdrawn(job))
            .map(|job| job.file_id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        for file_id in withdrawn_file_ids {
            let mut released_session_ids = Vec::new();
            let mut all_released = true;
            for job in jobs.iter().filter(|job| job.file_id == file_id) {
                let Some(upload_session_id) = job.relay_upload_session_id.clone() else {
                    continue;
                };
                let released = upload_session_landed(client, job).is_ok();
                if released {
                    released_session_ids.push(upload_session_id);
                } else {
                    all_released = false;
                }
            }
            if all_released {
                let Some(_store_ticket) = self
                    .authority
                    .enter_store_access_in_generation(store_generation)
                else {
                    return;
                };
                let _ = self.abandon_file_ingest_with_released_relay_sessions(
                    &file_id,
                    &released_session_ids,
                );
            }
        }
    }

    pub(in crate::files) fn ensure_current_file_scope_grant(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<(), FilesRuntimeError> {
        let space_id = self.files.file_tree_space_id_for_scope(scope_id)?;
        let grant = self
            .host
            .current_local_surface_grant(&facets_sync::SpaceId::from(space_id.as_str()))
            .map_err(super::super::errors::files_runtime_error_from_local_space_read)?;
        if grant.scope_id != *scope_id {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
            .into());
        }
        Ok(())
    }

    pub fn fetch_embedded_file_previews(
        &self,
        file_ids: &std::collections::BTreeSet<String>,
    ) -> Result<(), FilesRuntimeError> {
        if file_ids.is_empty() {
            return Ok(());
        }
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| files_runtime_error_from_cloud_relay_config_error(error,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_FETCH_EMBEDDED_FILE_PREVIEWS_1))?;
        self.require_remote_file_authority()?;
        let client = ObjectBrokerClient::new(configured.relay_config)?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        self.fetch_embedded_file_previews_with_broker(file_ids, &client, Some(&verifier))
    }

    pub(crate) fn fetch_embedded_file_previews_with_broker(
        &self,
        file_ids: &std::collections::BTreeSet<String>,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        for file_id in file_ids {
            let Some(manifest) = self
                .files
                .load_file_manifest_row(file_id)?
                .filter(|manifest| manifest.preview.is_some())
            else {
                continue;
            };
            self.authorize_file_materialization(&manifest.file_id, &manifest.scope_id)?;
            let local = self
                .files
                .store
                .files_store_handle_lock()?
                .file_revision_encryption_frames_exist(
                    &manifest.file_id,
                    &manifest.revision_id,
                    facets_store::FileRevisionRendition::Preview,
                )?;
            if !local {
                self.files.download_preview_frames_with_broker(
                    client,
                    &manifest,
                    cloud_session_verifier,
                )?;
            }
        }
        Ok(())
    }

    fn upload_file_job_with_authority(
        &self,
        client: &ObjectBrokerClient,
        job: StoredFileUploadJob,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        claim: &FileUploadClaim<'_>,
    ) -> Result<facets_sync::SpaceId, FilesRuntimeError> {
        let (manifest, context) = {
            let _store_ticket = super::super::broker_client::upload_store_ticket(claim,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_FILE_JOB_WITH_AUTHORITY_UPLOAD_STORE_TICKET_1)?;
            let manifest = self.files.upload_job_manifest(&job)?;
            let context =
                self.authorize_file_materialization(&manifest.file_id, &manifest.scope_id)?;
            (manifest, context)
        };
        self.files.upload_file_job_with_broker(
            self,
            client,
            job,
            manifest,
            &context,
            cloud_session_verifier,
            claim,
        )
    }

    pub fn materialize_file_against_configured_relay_if_available(
        &self,
        file_id: &str,
    ) -> Result<bool, FilesRuntimeError> {
        let Ok(configured) = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| files_runtime_error_from_cloud_relay_config_error(error,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_MATERIALIZE_FILE_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1))
        else {
            return Ok(false);
        };
        self.require_remote_file_authority()?;
        let client = ObjectBrokerClient::new(configured.relay_config)?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        self.materialize_file_with_authority(file_id, &client, Some(&verifier))?;
        Ok(true)
    }

    pub fn observe_file_upload_state_changes(&self, observer: crate::FileUploadObserver) {
        self.files.set_upload_state_observer(observer);
    }

    pub fn stop_observing_file_upload_state_changes(&self) {
        self.files.clear_upload_state_observer();
    }

    pub fn drain_file_transfer_completions(&self) -> Vec<FileTransferCompletion> {
        self.files.drain_transfer_completions()
    }

    fn materialize_file_with_authority(
        &self,
        file_id: &str,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        let store_access = self.file_store_access_in_current_generation();
        let manifest = self
            .files
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(
            crate::RuntimeDiagnosticErrorClass::FILES_METADATA_MATERIALIZE_FILE_WITH_AUTHORITY_1,
        ))?;
        let completed_file_id = manifest.file_id.clone();
        let completed_display_name = manifest.display_name.clone();
        let context = self.authorize_file_materialization(&manifest.file_id, &manifest.scope_id)?;
        let authority_now = self.file_authority_now()?;
        let materialized = self.files.materialize_file_with_broker(
            manifest,
            &context,
            client,
            cloud_session_verifier,
            &store_access,
            &authority_now,
        )?;
        self.files.record_transfer_completion(
            completed_file_id,
            completed_display_name,
            FileTransferCompletionKind::Download,
        );
        Ok(materialized)
    }

    pub(crate) fn require_remote_file_authority(&self) -> Result<(), FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return Err(FilesRuntimeError::Authority(
                FilesAuthorityError::RuntimeUnavailable(error.into()),
            ));
        }
        if !self.host.files_provider_context_available() {
            return Err(FilesRuntimeError::Authority(
                FilesAuthorityError::ProviderUnavailable,
            ));
        }
        Ok(())
    }

    pub fn cleanup_all_file_plaintext(
        &self,
        authority_state: FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), FilesRuntimeError> {
        self.files
            .cleanup_all_file_plaintext(authority_state, cleanup_reason)
    }

    pub fn retry_revoked_scope_plaintext_cleanup(&self) -> Result<(), FilesRuntimeError> {
        self.files.retry_revoked_scope_plaintext_cleanup()
    }

    pub fn cleanup_file_plaintext_for_scope(
        &self,
        scope_id: Option<&facets_sync::ScopeId>,
        authority_state: FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), FilesRuntimeError> {
        self.files
            .cleanup_file_plaintext_for_scope(scope_id, authority_state, cleanup_reason)
            .inspect_err(|error| {
                self.files.store.record_failure(
                    crate::RuntimeDiagnosticStage::REVOKED_SCOPE_PLAINTEXT_CLEANUP,
                    crate::RuntimeDiagnosticErrorClass::FILES_SCOPE_PLAINTEXT_CLEANUP_FAILED,
                    error.diagnostic_class(),
                );
            })
    }

    pub fn prepare_delete(
        &self,
        request: PrepareDeleteRequest,
    ) -> Result<DeleteConfirmationSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let space_id = request.space_id.clone();
        let candidate = self
            .files
            .permanent_delete_confirmation_candidate(request)?;
        let context = self
            .host
            .current_file_authority_context_for_space(&space_id)?;
        let mut summary = self
            .files
            .complete_permanent_delete_confirmation(candidate, &context)?;
        summary.used_in_documents = self.documents_using_file(&space_id, &summary.file_id)?;
        Ok(summary)
    }

    pub fn delete_file_permanently_mutation(
        &self,
        request: DeleteFilePermanentlyRequest,
    ) -> Result<HostMutationAppliedSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let context = self
            .host
            .current_file_authority_context_for_space(&request.space_id)?;
        if !FileUploadDurabilityState::Durable
            .permitted_actions(context.file_action_caller(""))
            .contains(&crate::FileAction::DeletePermanently)
        {
            return Err(FilesRuntimeError::Authority(
                super::FilesAuthorityError::InvalidFileAuthority,
            ));
        }
        let ledger_request = facets_store::ShellMutationRequest::new(
            facets_store::ShellMutationScope::Space(request.space_id.clone()),
            crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
            "files.delete.permanent",
            serde_json::json!([request.space_id, request.file_id]),
        );
        if let Some(generation) = self.load_replayed_files_mutation_generation(&ledger_request)? {
            return Ok(HostMutationAppliedSummary { generation });
        }
        let ledger_entry = crate::new_applied_host_mutation_entry(ledger_request)?;
        if let Some(candidate) = self
            .files
            .existing_permanent_delete_candidate(&request.file_id)?
        {
            if self
                .files
                .completed_permanent_delete_matches_context(candidate, &request, &context)?
            {
                return Ok(HostMutationAppliedSummary {
                    generation: self.record_applied_files_mutation_after_commit(ledger_entry),
                });
            }
        }
        self.files
            .permanent_delete_candidate(&request.file_id, &request.space_id)?;
        self.files.ensure_file_action_permitted(
            &request.file_id,
            crate::FileAction::DeletePermanently,
            &context,
        )?;
        if self
            .file_manifest_summary(&request.file_id)?
            .is_some_and(|file| file.upload_state == FileUploadDurabilityState::FailedClosed)
        {
            match self.abandon_failed_file_ingest_before_provider_bytes(&request.file_id) {
                Ok(()) => {
                    return Ok(HostMutationAppliedSummary {
                        generation: self.record_applied_files_mutation_after_commit(ledger_entry),
                    });
                }
                Err(FilesRuntimeError::RemoteObjectStoreUnavailable(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.delete_file_permanently(
            &request.file_id,
            &request.space_id,
            crate::FileAction::DeletePermanently,
        )?;
        Ok(HostMutationAppliedSummary {
            generation: self.record_applied_files_mutation_after_commit(ledger_entry),
        })
    }

    pub fn withdraw_file_upload_mutation(
        &self,
        request: WithdrawFileUploadRequest,
    ) -> Result<HostMutationAppliedSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let ledger_request = facets_store::ShellMutationRequest::new(
            facets_store::ShellMutationScope::Space(request.space_id.clone()),
            crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
            "files.upload.withdraw",
            serde_json::json!([request.space_id, request.file_id]),
        );
        if let Some(generation) = self.load_replayed_files_mutation_generation(&ledger_request)? {
            return Ok(HostMutationAppliedSummary { generation });
        }
        let ledger_entry = crate::new_applied_host_mutation_entry(ledger_request)?;
        let context = self
            .host
            .current_file_authority_context_for_space(&request.space_id)?;
        self.files.ensure_file_action_permitted(
            &request.file_id,
            crate::FileAction::WithdrawUpload,
            &context,
        )?;
        let stale_upload = FilesRuntimeError::Authority(FilesAuthorityError::RuntimeUnavailable(
            crate::SyncGateRefusal::StaleFileUploadJob,
        ));
        if !self
            .files
            .file_transfer_gate(&request.file_id)?
            .request_upload_cancel()
        {
            return Err(stale_upload);
        }
        if self
            .files
            .load_file_manifest_row(&request.file_id)?
            .is_some_and(|manifest| manifest.preview_relay_object_id.is_some())
        {
            self.delete_file_permanently(
                &request.file_id,
                &request.space_id,
                crate::FileAction::WithdrawUpload,
            )?;
        } else {
            let job = self
                .files
                .list_file_upload_jobs()?
                .into_iter()
                .find(|job| job.file_id == request.file_id && upload_job_is_unfinished(job))
                .ok_or(FilesRuntimeError::MissingFileMetadata(
                    crate::RuntimeDiagnosticErrorClass::FILES_METADATA_WITHDRAW_FILE_UPLOAD_MUTATION_1,
                ))?;
            self.files
                .fail_upload_job_if_current(
                    job,
                    FileUploadJobState::FailedClosed,
                    None,
                    WITHDRAWN_UPLOAD_REASON.to_string(),
                )?
                .ok_or(stale_upload)?;
            if !self
                .files
                .list_file_upload_jobs()?
                .iter()
                .any(|job| job.file_id == request.file_id && job.relay_upload_session_id.is_some())
            {
                self.abandon_file_ingest_with_released_relay_sessions(&request.file_id, &[])?;
            }
        }
        self.reconcile_space_file_search_rows(&request.space_id);
        Ok(HostMutationAppliedSummary {
            generation: self.record_applied_files_mutation_after_commit(ledger_entry),
        })
    }

    pub(crate) fn delete_file_permanently(
        &self,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        action: crate::FileAction,
    ) -> Result<super::FileManifestSummary, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let candidate = self.files.permanent_delete_candidate(file_id, space_id)?;
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        let candidate = self
            .files
            .authorize_permanent_delete_candidate(candidate, &context, action)?;
        let summary = self.file_manifest_summary(candidate.file_id())?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_DELETE_FILE_PERMANENTLY_1,
            )
        })?;
        let tombstone = self.files.record_permanent_delete_tombstone(candidate)?;
        self.author_permanent_delete_operation(&tombstone, space_id)?;
        Ok(summary)
    }

    #[cfg(feature = "test-support")]
    pub fn delete_file_permanently_with_relay_config(
        &self,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        config: RelayClientConfig,
        publish_files_tree_outbox: impl FnOnce(&facets_sync::SpaceId),
    ) -> Result<super::FileManifestSummary, FilesRuntimeError> {
        let summary =
            self.delete_file_permanently(file_id, space_id, crate::FileAction::DeletePermanently)?;
        publish_files_tree_outbox(space_id);
        let client = ObjectBrokerClient::new(config)?;
        let tombstone = self
            .files
            .load_file_manifest_tombstone(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_DELETE_FILE_PERMANENTLY_WITH_RELAY_CONFIG_1))?;
        self.drain_revision_delete_tombstone(&client, tombstone, None)?;
        Ok(summary)
    }

    fn author_permanent_delete_operation(
        &self,
        tombstone: &facets_store::StoredFileManifestTombstone,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), FilesRuntimeError> {
        let revision = tombstone.target.revision()?;
        let projection = self.files.prepare_permanent_file_delete_projection(
            &revision.file_id,
            &revision.revision_id,
            &revision.scope_id,
            space_id,
        )?;
        self.project_prepared_permanent_file_delete(&projection)
    }

    fn drain_revision_delete_tombstone(
        &self,
        client: &ObjectBrokerClient,
        tombstone: facets_store::StoredFileManifestTombstone,
        cloud_session_verifier: Option<
            &facets_runtime_foundation::cloud_session::authority::RuntimeCloudSessionFenceVerifier<
                '_,
            >,
        >,
    ) -> Result<RevisionDeleteDrainStep, FilesRuntimeError> {
        use super::super::permanent_delete::PermanentDeletePublication;
        let revision = tombstone.target.revision()?.clone();
        let space_id = self
            .files
            .file_tree_space_id_for_scope(&revision.scope_id)?;
        if tombstone.reason == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON
            && tombstone.state == facets_store::FileManifestTombstoneState::DeletePending
        {
            match self.files.permanent_delete_publication(
                &tombstone,
                &facets_sync::SpaceId::from(space_id.as_str()),
            )? {
                PermanentDeletePublication::Published => {}
                PermanentDeletePublication::Awaiting => {
                    return Ok(RevisionDeleteDrainStep::AwaitingPublication);
                }
                PermanentDeletePublication::Unauthored
                    if self
                        .host
                        .current_file_authority_context_for_space(&facets_sync::SpaceId::from(
                            space_id.as_str(),
                        ))?
                        .can_permanently_delete_files() =>
                {
                    self.author_permanent_delete_operation(
                        &tombstone,
                        &facets_sync::SpaceId::from(space_id.as_str()),
                    )?;
                    return Ok(RevisionDeleteDrainStep::AwaitingPublication);
                }
                PermanentDeletePublication::Unauthored | PermanentDeletePublication::Refused => {
                    self.ensure_current_file_scope_grant(&revision.scope_id)?;
                    self.discard_unpublished_permanent_file_delete(
                        &tombstone,
                        &facets_sync::SpaceId::from(space_id.as_str()),
                    )?;
                    super::report_files_failure(
                        self,
                        crate::RuntimeDiagnosticStage::PERMANENT_DELETE_PUBLICATION,
                        FilesAuthorityError::InvalidFileAuthority.gate_failure(),
                    );
                    return Ok(RevisionDeleteDrainStep::PublicationRefused);
                }
            }
        } else if !self.owns_cleanup_space(&facets_sync::SpaceId::from(space_id.as_str()))? {
            return Ok(RevisionDeleteDrainStep::NotOwned);
        }
        self.ensure_current_file_scope_grant(&revision.scope_id)?;
        let mut prepared = self.files.prepare_file_revision_delete_with_broker(
            client,
            tombstone,
            cloud_session_verifier,
        )?;
        self.finish_prepared_file_revision_delete(&mut prepared, client, cloud_session_verifier)?;
        self.ensure_current_file_scope_grant(&revision.scope_id)?;
        self.project_and_complete_file_delete(prepared, &revision, &space_id)?;
        Ok(RevisionDeleteDrainStep::Completed)
    }

    pub(crate) fn discard_unpublished_permanent_file_delete(
        &self,
        tombstone: &facets_store::StoredFileManifestTombstone,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), FilesRuntimeError> {
        if self
            .files
            .discard_unpublished_permanent_file_delete(tombstone, space_id)?
        {
            self.repair_file_tree_projection_for_space(space_id)?;
        }
        Ok(())
    }

    pub fn drain_pending_file_deletes_against_configured_relay_if_available(
        &self,
        clock: &crate::FileUploadClock,
    ) -> Result<FileDeleteDrainReport, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let now_unix_ms = upload_clock_now_unix_ms(clock)?;
        let mut report = FileDeleteDrainReport::default();
        let sessionless = self
            .host
            .configured_sessionless_relay_config()
            .map_err(|error| {
                crate::files::object_broker_transport::object_broker_sync_error(
                    error,
                    facets_runtime_foundation::RelayClientFailureSite::FilesBrokerSessionlessConfig,
                )
            })?;
        if let (Some(config), true) = (sessionless, self.cleanup_account_id().is_ok()) {
            let ledger = ObjectBrokerClient::new(config)?;
            report.cleanup_status_changed =
                self.drain_space_cleanup_requests(&ledger, None, now_unix_ms)?;
            report.account_deletion_changed =
                self.drain_account_backup_cleanup(&ledger, None, now_unix_ms)?;
        } else {
            self.defer_due_space_cleanups(now_unix_ms)?;
        }
        let Ok(configured) = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| files_runtime_error_from_cloud_relay_config_error(error,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_DELETES_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1))
        else {
            for tombstone in self.files.pending_file_revision_deletes(now_unix_ms)? {
                self.files
                    .defer_file_revision_delete(&tombstone, now_unix_ms)?;
            }
            return Ok(report);
        };
        let client = ObjectBrokerClient::new(configured.relay_config)?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        self.drain_pending_file_deletes_with_broker(
            &client,
            Some(&verifier),
            Some(&configured.cloud_session_fence),
            report,
            now_unix_ms,
        )
    }

    fn drain_pending_file_deletes_with_broker(
        &self,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<
            &facets_runtime_foundation::cloud_session::authority::RuntimeCloudSessionFenceVerifier<
                '_,
            >,
        >,
        cloud_session_fence: Option<&crate::RuntimeCloudSessionRequestFence>,
        mut report: FileDeleteDrainReport,
        now_unix_ms: u64,
    ) -> Result<FileDeleteDrainReport, FilesRuntimeError> {
        let discovery = self.discover_owner_cleanup_tombstones(client);
        let tombstones = self.files.pending_file_revision_deletes(now_unix_ms)?;
        for (position, tombstone) in tombstones.iter().cloned().enumerate() {
            let result = match &tombstone.target {
                facets_store::FileManifestTombstoneTarget::Revision(revision) => {
                    match self.drain_revision_delete_tombstone(
                        client,
                        tombstone.clone(),
                        cloud_session_verifier,
                    ) {
                        Ok(RevisionDeleteDrainStep::Completed) => Ok(()),
                        Ok(RevisionDeleteDrainStep::PublicationRefused) => {
                            report.failed_file_ids.push(revision.file_id.clone());
                            self.files
                                .defer_file_revision_delete(&tombstone, now_unix_ms)?;
                            continue;
                        }
                        Ok(RevisionDeleteDrainStep::AwaitingPublication) => {
                            continue;
                        }
                        Ok(RevisionDeleteDrainStep::NotOwned) => {
                            self.files
                                .defer_file_revision_delete(&tombstone, now_unix_ms)?;
                            continue;
                        }
                        Err(error) => Err(error),
                    }
                }
                facets_store::FileManifestTombstoneTarget::Backup { account_id, .. } => {
                    if self.cleanup_account_id()? != *account_id {
                        self.files
                            .defer_file_revision_delete(&tombstone, now_unix_ms)?;
                        continue;
                    }
                    self.dispatch_provider_cleanup_tombstone(
                        client,
                        tombstone.clone(),
                        cloud_session_verifier,
                    )
                    .and_then(|()| {
                        self.files
                            .mark_file_revision_tombstone_state(
                                &tombstone,
                                facets_store::FileManifestTombstoneState::DeleteCompleted,
                            )
                            .map(|_| ())
                    })
                }
            };
            if let Err(error) = &result {
                self.invalidate_rejected_file_cloud_session(error, cloud_session_fence);
                let current = self
                    .files
                    .store
                    .files_store_handle_lock()?
                    .load_provider_cleanup_tombstone(&tombstone.tombstone_id)?
                    .unwrap_or(tombstone.clone());
                if should_preserve_file_job_state(error) {
                    self.files
                        .defer_file_revision_delete(&current, now_unix_ms)?;
                    for remaining in tombstones.iter().skip(position.saturating_add(1)) {
                        self.files
                            .defer_file_revision_delete(remaining, now_unix_ms)?;
                    }
                    return result.map(|()| report);
                }
                self.files
                    .record_file_revision_delete_failure(&current, error, now_unix_ms)?;
            }
            if let facets_store::FileManifestTombstoneTarget::Revision(revision) = tombstone.target
            {
                match result {
                    Ok(()) => report.completed_file_ids.push(revision.file_id),
                    Err(ref error) if is_retryable_revision_delete_error(error) => {
                        report.retryable_file_ids.push(revision.file_id)
                    }
                    Err(diagnostic_discard_error) => {
                        let diagnostic_discard_step =
                            crate::RuntimeDiagnosticErrorClass::FILES_DELETE_DRAIN_OUTCOME;
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_error.diagnostic_class(),
                            false,
                        );
                        report.failed_file_ids.push(revision.file_id)
                    }
                }
            }
        }
        if !report.completed_file_ids.is_empty() {
            self.files
                .store
                .files_store_handle_lock()?
                .release_file_upload_jobs_parked_for_failure(
                    &FilesRuntimeError::QuotaDenied.persisted_reason(),
                )?;
        }
        discovery?;
        Ok(report)
    }

    fn project_and_complete_file_delete(
        &self,
        prepared: super::super::revision_delete::PreparedFileRevisionDelete,
        revision: &facets_store::FileRevisionTombstoneTarget,
        space_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        if prepared.tombstone.reason == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON {
            let projection = self.files.prepare_permanent_file_delete_projection(
                &revision.file_id,
                &revision.revision_id,
                &revision.scope_id,
                &facets_sync::SpaceId::from(space_id),
            )?;
            self.project_prepared_permanent_file_delete(&projection)?;
        }
        self.files.complete_file_revision_delete(prepared)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_invalidate_rejected_file_cloud_session(
        &self,
        error: &FilesRuntimeError,
        cloud_session_fence: Option<&crate::RuntimeCloudSessionRequestFence>,
    ) {
        self.invalidate_rejected_file_cloud_session(error, cloud_session_fence)
    }

    pub(crate) fn invalidate_rejected_file_cloud_session(
        &self,
        error: &FilesRuntimeError,
        cloud_session_fence: Option<&crate::RuntimeCloudSessionRequestFence>,
    ) {
        if matches!(
            error,
            FilesRuntimeError::RelayDenied(facets_sync::RelayErrorCode::SessionExpired)
        ) {
            if let Some(fence) = cloud_session_fence {
                self.host.clear_cloud_session_if_fence_current(fence);
            }
        }
    }

    pub(super) fn file_authority_now(
        &self,
    ) -> Result<
        impl Fn(
                &mut super::super::store::FilesStoreGuard<'_>,
                &FileAuthorityContext,
            ) -> Result<u64, FilesAuthorityError>
            + '_,
        FilesAuthorityError,
    > {
        let requester = self.host.file_authority_requester()?;
        Ok(
            move |store: &mut super::super::store::FilesStoreGuard<'_>,
                  context: &FileAuthorityContext| {
                let current = self.host.held_store_file_authority_context(
                    store.held_store(),
                    &requester,
                    &context.grant().scope_id,
                    context.purpose(),
                )?;
                let (held, now) = (context.grant(), current.grant());
                if current.binding() != context.binding()
                    || current.device_binding_id() != context.device_binding_id()
                    || now.space_id != held.space_id
                    || now.scope_id != held.scope_id
                    || now.stream_id != held.stream_id
                    || now.participant_id != held.participant_id
                    || now.device_id != held.device_id
                {
                    return Err(FilesAuthorityError::InvalidFileAuthority);
                }
                Ok(now.accepted_epoch)
            },
        )
    }

    pub(crate) fn authorize_file_materialization(
        &self,
        file_id: &str,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        let requester = self.host.file_authority_requester()?;
        let mut store = self.files.file_materialization_authority_hold()?;
        let context = self.host.held_store_file_authority_context(
            store.held_store(),
            &requester,
            scope_id,
            facets_runtime_foundation::runtime_authority::FileAuthorityPurpose::Read,
        )?;
        context.require_relay_access()?;
        self.files
            .ensure_file_materialization_authority_in_store(&mut store, file_id, &context)?;
        Ok(context)
    }

    pub(crate) fn authorize_file_download_materialization(
        &self,
        file_id: &str,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        let requester = self.host.file_authority_requester()?;
        let mut store = self.files.file_download_materialization_authority_hold()?;
        let context = self.host.held_store_file_authority_context(
            store.held_store(),
            &requester,
            scope_id,
            facets_runtime_foundation::runtime_authority::FileAuthorityPurpose::Read,
        )?;
        context.require_relay_access()?;
        self.files
            .ensure_file_download_materialization_authority_in_store(
                &mut store,
                file_id,
                revision_id,
                &context,
                &super::super::authority::minted_in_this_hold,
            )?;
        Ok(context)
    }
}

const WITHDRAWN_UPLOAD_REASON: &str = "upload-withdrawn";

fn upload_job_is_unfinished(job: &StoredFileUploadJob) -> bool {
    matches!(
        job.state,
        FileUploadJobState::PendingQuotaReservation
            | FileUploadJobState::FailedRetryable
            | FileUploadJobState::Uploading
            | FileUploadJobState::Finalizing
    )
}

pub(in crate::files) fn upload_job_is_withdrawn(job: &StoredFileUploadJob) -> bool {
    job.state == FileUploadJobState::FailedClosed
        && job.last_failure.as_deref() == Some(WITHDRAWN_UPLOAD_REASON)
}

pub(in crate::files) fn upload_session_landed(
    client: &ObjectBrokerClient,
    job: &facets_store::StoredFileUploadJob,
) -> Result<bool, FilesRuntimeError> {
    use super::super::object_broker_transport::{
        AbortFileRevisionUploadRequest, FileRevisionUploadSessionLookup, FileRevisionUploadState,
        FileRevisionUploadStatusRequest,
    };
    let Some(upload_session_id) = job.relay_upload_session_id.clone() else {
        return Ok(false);
    };
    if job.state == FileUploadJobState::Completed {
        return Ok(true);
    }
    let Err(refused) = client.abort_file_revision_upload(
        &job.scope_id,
        AbortFileRevisionUploadRequest {
            client_mutation_id: job.job_id.clone(),
            upload_session_id: upload_session_id.clone(),
        },
    ) else {
        return Ok(false);
    };
    match client.file_revision_upload_status(
        &job.scope_id,
        FileRevisionUploadStatusRequest { upload_session_id },
    )? {
        FileRevisionUploadSessionLookup::Known(status) => match status.state {
            FileRevisionUploadState::Available => Ok(true),
            FileRevisionUploadState::Aborted => Ok(false),
            _ => Err(refused),
        },
        FileRevisionUploadSessionLookup::Missing => Ok(false),
    }
}

fn upload_was_stopped(error: &FilesRuntimeError) -> bool {
    matches!(
        error,
        FilesRuntimeError::Authority(FilesAuthorityError::RuntimeUnavailable(
            crate::SyncGateRefusal::FileUploadCancelled
        ))
    )
}

fn claimable_upload_jobs(
    files: &super::super::FilesRuntime,
    attempted: &std::collections::BTreeSet<String>,
    now_unix_ms: u64,
) -> Result<Vec<StoredFileUploadJob>, FilesRuntimeError> {
    let due = files
        .list_due_file_upload_job_ids(now_unix_ms)?
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let plaintext_sizes = files
        .list_file_manifest_rows()?
        .into_iter()
        .map(|manifest| (manifest.file_id, manifest.plaintext_size_bytes))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut claimable = files
        .list_file_upload_jobs()?
        .into_iter()
        .filter(|job| due.contains(&job.job_id) && !attempted.contains(&job.job_id))
        .collect::<Vec<_>>();
    claimable.sort_by_key(|job| {
        (
            job.rendition != facets_store::FileRevisionRendition::Preview,
            plaintext_sizes
                .get(&job.file_id)
                .copied()
                .unwrap_or(u64::MAX),
        )
    });
    Ok(claimable)
}

fn drain_file_upload_jobs<Attempt, RecordFailure>(
    files: &super::super::FilesRuntime,
    teardown_gate: &facets_runtime_foundation::runtime_authority::teardown_gate::RuntimeStoreAccessGate,
    clock: &crate::FileUploadClock,
    attempt: Attempt,
    record_failure: RecordFailure,
) -> Result<FileUploadDrainReport, FilesRuntimeError>
where
    Attempt: Fn(StoredFileUploadJob, &FileUploadClaim<'_>) -> Result<(), FilesRuntimeError> + Sync,
    RecordFailure: Fn(&FilesRuntimeError, bool) + Sync,
{
    let now_unix_ms = upload_clock_now_unix_ms(clock)?;
    let scheduler = &files.upload_scheduler;
    let store_generation = teardown_gate.store_access_generation();
    let workers = scheduler.reserve_workers();
    let attempted = std::sync::Mutex::new(std::collections::BTreeSet::<String>::new());
    let report = std::sync::Mutex::new(FileUploadDrainReport::default());
    let fatal = std::sync::Mutex::new(None::<FilesRuntimeError>);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                let mut worker = scheduler.reserved_worker();
                loop {
                    let seen_work_generation = scheduler.work_generation();
                    let Some(store_ticket) =
                        teardown_gate.enter_store_access_in_generation(store_generation)
                    else {
                        return;
                    };
                    let claimable = {
                        let attempted = attempted
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        claimable_upload_jobs(files, &attempted, now_unix_ms)
                    };
                    drop(store_ticket);
                    let claimable = match claimable {
                        Ok(claimable) => claimable,
                        Err(error) => {
                            *fatal
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
                            return;
                        }
                    };
                    let claim =
                        match scheduler.claim_first(&claimable, teardown_gate, store_generation) {
                            FileUploadClaimAttempt::Claimed(claim) => claim,
                            FileUploadClaimAttempt::DeviceLimitReached => {
                                scheduler.wait_for_device_slot();
                                continue;
                            }
                            FileUploadClaimAttempt::Suspended => return,
                            FileUploadClaimAttempt::NothingClaimable => {
                                if worker.retire_unless_work_since(seen_work_generation) {
                                    return;
                                }
                                continue;
                            }
                        };
                    let Some(job) = claimable
                        .into_iter()
                        .find(|job| job.job_id == claim.job_id())
                    else {
                        continue;
                    };
                    if !attempted
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(job.job_id.clone())
                    {
                        continue;
                    }
                    let result = attempt(job.clone(), &claim);
                    drop(claim);
                    let Some(_store_ticket) =
                        teardown_gate.enter_store_access_in_generation(store_generation)
                    else {
                        return;
                    };
                    let outcome = record_upload_outcome(
                        files,
                        job,
                        result.as_ref().map(|_| ()),
                        clock,
                        &record_failure,
                    );
                    let mut report = report
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    match outcome {
                        Ok(outcome) => outcome.apply(&mut report),
                        Err(error) => {
                            *fatal
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
                        }
                    }
                }
            });
        }
    });
    if let Some(error) = fatal
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        return Err(error);
    }
    let mut report = report
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(_store_ticket) = teardown_gate.enter_store_access_in_generation(store_generation)
    else {
        return Ok(report);
    };
    for job in files.list_file_upload_jobs()? {
        let retry_scheduled = job
            .next_retry_after_unix_ms
            .is_some_and(|retry_after| retry_after > now_unix_ms);
        if upload_job_is_unfinished(&job)
            && (retry_scheduled || job.state == FileUploadJobState::FailedRetryable)
            && !report.retryable_file_ids.contains(&job.file_id)
        {
            report.record_retryable_file(job.file_id);
        }
    }
    Ok(report)
}

enum FileUploadOutcome {
    Completed(String),
    Retryable(String),
    Failed(String),
    Stopped,
}

impl FileUploadOutcome {
    fn apply(self, report: &mut FileUploadDrainReport) {
        match self {
            Self::Completed(file_id) => report.completed_file_ids.push(file_id),
            Self::Retryable(file_id) => report.record_retryable_file(file_id),
            Self::Failed(file_id) => report.failed_file_ids.push(file_id),
            Self::Stopped => {}
        }
    }
}

fn record_upload_outcome(
    files: &super::super::FilesRuntime,
    job: StoredFileUploadJob,
    result: Result<(), &FilesRuntimeError>,
    clock: &crate::FileUploadClock,
    record_failure: &(dyn Fn(&FilesRuntimeError, bool) + Sync),
) -> Result<FileUploadOutcome, FilesRuntimeError> {
    let error = match result {
        Ok(()) => return Ok(FileUploadOutcome::Completed(job.file_id)),
        Err(error) => error,
    };
    if upload_was_stopped(error) {
        return Ok(FileUploadOutcome::Stopped);
    }
    record_failure(error, upload_failure_is_retryable(error));
    let failed_at_unix_ms = upload_clock_now_unix_ms(clock)?;
    let file_id = job.file_id.clone();
    let Some(latest_job) = files.reload_upload_job_for_failure(&job)? else {
        return Ok(FileUploadOutcome::Stopped);
    };
    if should_preserve_file_job_state(error) {
        files.defer_upload_job_if_current(
            latest_job,
            failed_at_unix_ms.saturating_add(crate::FILE_UPLOAD_MINIMUM_RETRY_DELAY_MS),
        )?;
        return Ok(FileUploadOutcome::Retryable(file_id));
    }
    let failed = files.record_upload_failure(latest_job, error, failed_at_unix_ms)?;
    if failed.state == FileUploadJobState::FailedClosed {
        Ok(FileUploadOutcome::Failed(file_id))
    } else {
        Ok(FileUploadOutcome::Retryable(file_id))
    }
}

enum RevisionDeleteDrainStep {
    Completed,
    AwaitingPublication,
    PublicationRefused,
    NotOwned,
}
