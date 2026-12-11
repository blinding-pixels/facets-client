use super::file_upload_scheduler::FileUploadClaim;
use super::object_broker_transport::{
    AbortFileRevisionUploadRequest, BeginFileRevisionUploadRequest,
    CompleteFileRevisionUploadRequest, ExtendFileRevisionUploadRequest, FileRevisionUploadBegin,
    FileRevisionUploadPart, FileRevisionUploadSessionLookup, FileRevisionUploadState,
    FileRevisionUploadStatusRequest, IssueFileRevisionUploadGrantRequest, ObjectBrokerClient,
    ObjectEdgeTransferObserver, QuotaReservationRequest, RevisionCiphertextSource,
    StoredRevisionCiphertextSource,
};
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::{
    FileAuthorityContext, FileTransferCompletionKind, FilesAuthorityError, FilesRuntime,
    FilesRuntimeError, RuntimeCloudSessionFenceVerifier, MAX_CLOUD_FILE_REVISION_BYTES,
};
use facets_store::{
    FileRevisionRendition, FileUploadJobState, NewFileUploadJob, StoreError, StoredFileUploadJob,
};
use facets_sync::relay::transport::object_broker::{
    file_revision_reservation_answers_request, FILE_REVISION_B2_PART_SIZE_BYTES,
};
use std::sync::Arc;

const ACCOUNT_UPLOAD_SLOT_RECHECK_STEP: std::time::Duration = std::time::Duration::from_millis(100);
const ACCOUNT_UPLOAD_SLOT_RECHECK_STEPS: u32 = 10;

impl FilesRuntime {
    pub(super) fn upload_job_manifest(
        &self,
        job: &StoredFileUploadJob,
    ) -> Result<facets_store::StoredFileManifestRow, FilesRuntimeError> {
        let manifest = self.load_file_manifest_row(&job.file_id)?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_UPLOAD_JOB_MANIFEST_1,
            )
        })?;
        let diagnostic = if manifest.revision_id != job.revision_id {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_JOB_MANIFEST_CONTRACT_1_REVISION_ID)
        } else if manifest.scope_id != job.scope_id {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_JOB_MANIFEST_CONTRACT_1_SCOPE_ID)
        } else {
            None
        };
        if let Some(diagnostic) = diagnostic {
            return Err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(
                diagnostic,
            ));
        }
        Ok(manifest)
    }

    pub(super) fn upload_file_job_with_broker(
        &self,
        runtime: &RuntimeFiles<'_, impl FilesRuntimeHost + ?Sized>,
        client: &ObjectBrokerClient,
        job: StoredFileUploadJob,
        manifest: facets_store::StoredFileManifestRow,
        context: &FileAuthorityContext,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        claim: &FileUploadClaim<'_>,
    ) -> Result<facets_sync::SpaceId, FilesRuntimeError> {
        context.require_publish()?;
        let transfer_gate = self.file_transfer_gate(&job.file_id)?;
        transfer_gate.operation.serialize(
            || -> Result<facets_sync::SpaceId, FilesRuntimeError> {
                ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_1)?;
                let rendition = job.rendition;
                let (relay_file_id, relay_revision_id) = manifest
                    .relay_revision_address(rendition)
                    .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_1))?;
                let rendition_plaintext_size_bytes = match rendition {
                    FileRevisionRendition::Original => Some(manifest.plaintext_size_bytes),
                    FileRevisionRendition::Preview => manifest
                        .preview
                        .as_ref()
                        .map(|preview| preview.plaintext_size_bytes),
                }
                .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_2))?;
                let encrypted_revision_size_bytes = upload_store_ticket(claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_1)
                    .and_then(|_store_ticket| {
                        Ok(self
                            .store
                            .files_store_handle_lock()?
                            .file_revision_ciphertext_size(
                                &job.file_id,
                                &job.revision_id,
                                rendition,
                            )?)
                    })?
                    .filter(|stored_size| {
                        Some(*stored_size)
                            == facets_crypto::encrypted_file_revision_size(rendition_plaintext_size_bytes)
                    })
                    .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_3))?;
                ensure_cloud_file_revision_within_limit(encrypted_revision_size_bytes)?;

                let mut upload_job = job;
                let mut began_this_attempt = false;
                let status = loop {
                    if upload_job.relay_upload_session_id.is_none() {
                        upload_job = self.begin_upload_session(
                            client,
                            upload_job,
                            &manifest,
                            encrypted_revision_size_bytes,
                            &transfer_gate,
                            cloud_session_verifier,
                            claim,
                        )?;
                        began_this_attempt = true;
                    }
                    let upload_session_id = upload_job
                        .relay_upload_session_id
                        .clone()
                        .ok_or(FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_1))?;
                    let relay_object_id = upload_job
                        .relay_object_id
                        .clone()
                        .ok_or(FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_2))?;
                    let lookup = client.file_revision_upload_status(
                        &manifest.scope_id,
                        FileRevisionUploadStatusRequest {
                            upload_session_id: upload_session_id.clone(),
                        },
                    )?;
                    self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
                    if let FileRevisionUploadSessionLookup::Known(status) = lookup {
                        let binding_failure = if status.file_id != relay_file_id {
                            Some(
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_FILE_ID_INVALID,
                            )
                        } else if status.file_revision_id != relay_revision_id {
                            Some(
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_FILE_REVISION_ID_INVALID,
                            )
                        } else if status.upload_session_id != upload_session_id {
                            Some(
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_UPLOAD_SESSION_ID_INVALID,
                            )
                        } else if status.object_id != relay_object_id {
                            Some(
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_OBJECT_ID_INVALID,
                            )
                        } else if !valid_missing_revision_parts(
                                &status.missing_parts,
                                encrypted_revision_size_bytes,
                            ) {
                            Some(
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_MISSING_PARTS_INVALID,
                            )
                        } else {
                            None
                        };
                        if let Some(diagnostic) = binding_failure {
                            self.store.record_failure(
                                crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
                                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3,
                                diagnostic,
                            );
                            return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(diagnostic));
                        }
                        if !matches!(
                            status.state,
                            FileRevisionUploadState::Aborted | FileRevisionUploadState::Failed
                        ) {
                            break status;
                        }
                    }
                    if began_this_attempt {
                        return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_4));
                    }
                    ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_2)?;
                    upload_job = upload_store_ticket(claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_2)
                        .and_then(|_store_ticket| self.reset_closed_upload_session(upload_job))?;
                };
                let upload_session_id = status.upload_session_id.clone();
                let relay_object_id = status.object_id.clone();

                if status.state != FileRevisionUploadState::Available {
                    let missing_bytes = status
                        .missing_parts
                        .iter()
                        .map(|part| part.stored_size_bytes)
                        .sum::<u64>();
                    claim.begin_transfer(
                        encrypted_revision_size_bytes,
                        encrypted_revision_size_bytes.saturating_sub(missing_bytes),
                    );
                    self.notify_upload_state_changed();
                    let source: Arc<dyn RevisionCiphertextSource> = Arc::new(
                        StoredRevisionCiphertextSource::new(
                            self.store.clone(),
                            manifest.file_id.clone(),
                            manifest.revision_id.clone(),
                            rendition,
                            encrypted_revision_size_bytes,
                            claim.transfer(),
                        ),
                    );
                    let transfer_observer = self.upload_transfer_observer(claim, &transfer_gate);
                    for part in &status.missing_parts {
                        ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_3)?;
                        self.extend_upload_session(
                            client,
                            &manifest.scope_id,
                            &upload_session_id,
                            cloud_session_verifier,
                        )?;
                        let capability = client.issue_file_revision_upload_grant(
                            &manifest.scope_id,
                            IssueFileRevisionUploadGrantRequest {
                                upload_session_id: upload_session_id.clone(),
                                part_number: part.part_number,
                            },
                        )?;
                        self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
                        ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_4)?;
                        client.upload_file_revision_part(
                            &status.object_id,
                            &upload_session_id,
                            part,
                            &capability,
                            Arc::clone(&source),
                            Arc::clone(&transfer_observer),
                        )?;
                        self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
                    }

                    ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_5)?;
                    self.extend_upload_session(
                        client,
                        &manifest.scope_id,
                        &upload_session_id,
                        cloud_session_verifier,
                    )?;
                    if rendition == FileRevisionRendition::Original {
                        ensure_upload_completion_claimed(&transfer_gate,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_1)?;
                    }
                    upload_job = upload_store_ticket(claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_3).and_then(|_store_ticket| {
                        self.update_upload_job_state(
                            upload_job,
                            FileUploadJobState::Finalizing,
                            Some(upload_session_id.clone()),
                            Some(relay_object_id.clone()),
                            None,
                        )
                    })?;
                    let available = client.complete_file_revision_upload(
                        &manifest.scope_id,
                        CompleteFileRevisionUploadRequest {
                            client_mutation_id: upload_job.job_id.clone(),
                            upload_session_id: upload_session_id.clone(),
                        },
                    )?;
                    self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
                    let binding_failure = if available.file_id != relay_file_id {
                        Some(
                            crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_FILE_ID_INVALID,
                        )
                    } else if available.file_revision_id != relay_revision_id {
                        Some(
                            crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_FILE_REVISION_ID_INVALID,
                        )
                    } else if available.object_id != relay_object_id {
                        Some(
                            crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_OBJECT_ID_INVALID,
                        )
                    } else if available.ciphertext_size_bytes != encrypted_revision_size_bytes {
                        Some(
                            crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_CIPHERTEXT_SIZE_BYTES_INVALID,
                        )
                    } else {
                        None
                    };
                    if let Some(diagnostic) = binding_failure {
                        self.store.record_failure(
                            crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
                            crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5,
                            diagnostic,
                        );
                        return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(diagnostic));
                    }
                } else if rendition == FileRevisionRendition::Original {
                    ensure_upload_completion_claimed(&transfer_gate,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_2)?;
                } else {
                    ensure_upload_continues(&transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_6)?;
                }

                let _store_ticket = upload_store_ticket(claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_4)?;
                runtime.complete_file_upload_with_object_binding(
                    upload_job,
                    &relay_object_id,
                )?;
                self.notify_upload_state_changed();
                if rendition == FileRevisionRendition::Original {
                    self.record_transfer_completion(
                        manifest.file_id.clone(),
                        manifest.display_name.clone(),
                        FileTransferCompletionKind::Upload,
                    );
                }
                Ok(manifest.space_id)
            },
        )?
    }

    fn begin_upload_session(
        &self,
        client: &ObjectBrokerClient,
        job: StoredFileUploadJob,
        manifest: &facets_store::StoredFileManifestRow,
        encrypted_revision_size_bytes: u64,
        transfer_gate: &Arc<super::runtime::FileTransferGate>,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        claim: &FileUploadClaim<'_>,
    ) -> Result<StoredFileUploadJob, FilesRuntimeError> {
        let quota_reservation_id = format!("quota-{}", job.job_id);
        let (relay_file_id, relay_revision_id) = manifest
            .relay_revision_address(job.rendition)
            .ok_or(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ))?;
        let begun = loop {
            match client.begin_file_revision_upload(BeginFileRevisionUploadRequest {
                client_mutation_id: job.job_id.clone(),
                file_id: relay_file_id.to_string(),
                file_revision_id: relay_revision_id.to_string(),
                scope_id: manifest.scope_id.clone(),
                quota: QuotaReservationRequest {
                    reservation_id: quota_reservation_id.clone(),
                    encrypted_revision_size_bytes,
                },
            })? {
                FileRevisionUploadBegin::Begun(begun) => break begun,
                FileRevisionUploadBegin::AccountUploadSlotsFull => {
                    wait_for_account_upload_slot(transfer_gate, claim, &self.store)?;
                }
            }
        };
        self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
        let binding_failure = if begun.file_id != relay_file_id {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_FILE_ID_INVALID,
            )
        } else if begun.file_revision_id != relay_revision_id {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_FILE_REVISION_ID_INVALID,
            )
        } else if !file_revision_reservation_answers_request(
            &begun.quota_reservation_id,
            &quota_reservation_id,
            &begun.object_id,
        ) {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_QUOTA_RESERVATION_ID_INVALID,
            )
        } else if begun.upload_session_id.is_empty() {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_UPLOAD_SESSION_ID_INVALID,
            )
        } else if begun.object_id.is_empty() {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_OBJECT_ID_INVALID,
            )
        } else if !valid_revision_part_plan(&begun.parts, encrypted_revision_size_bytes) {
            Some(
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_PARTS_INVALID,
            )
        } else {
            None
        };
        if let Some(diagnostic) = binding_failure {
            self.store.record_failure(
                crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
                crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1,
                diagnostic,
            );
            return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(diagnostic));
        }
        let upload_session_id = begun.upload_session_id.clone();
        let begun_job_id = job.job_id.clone();
        match ensure_upload_continues(transfer_gate, claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_ENSURE_UPLOAD_CONTINUES_1).and_then(|()| {
            let _store_ticket = upload_store_ticket(claim,&self.store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_UPLOAD_STORE_TICKET_1)?;
            self.update_upload_job_state(
                job,
                FileUploadJobState::Uploading,
                Some(begun.upload_session_id),
                Some(begun.object_id),
                None,
            )
        }) {
            Ok(job) => Ok(job),
            Err(error) => {
                let _ = client.abort_file_revision_upload(
                    &manifest.scope_id,
                    AbortFileRevisionUploadRequest {
                        client_mutation_id: begun_job_id,
                        upload_session_id,
                    },
                );
                Err(error)
            }
        }
    }

    fn extend_upload_session(
        &self,
        client: &ObjectBrokerClient,
        scope_id: &facets_sync::ScopeId,
        upload_session_id: &str,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        let extension = client.extend_file_revision_upload_session(
            scope_id,
            ExtendFileRevisionUploadRequest {
                upload_session_id: upload_session_id.to_string(),
            },
        )?;
        self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
        if extension.upload_session_id != upload_session_id {
            return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_EXTEND_UPLOAD_SESSION_1));
        }
        Ok(())
    }

    fn reset_closed_upload_session(
        &self,
        job: StoredFileUploadJob,
    ) -> Result<StoredFileUploadJob, FilesRuntimeError> {
        let reset = self
            .store
            .files_store_handle_lock()?
            .reset_closed_file_upload_session_if_current(
                &job.job_id,
                job.state,
                job.updated_at_unix_ms,
            )?
            .ok_or(FilesRuntimeError::Authority(
                FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::StaleFileUploadJob),
            ))?;
        self.notify_upload_state_changed();
        Ok(reset)
    }

    fn upload_transfer_observer(
        &self,
        claim: &FileUploadClaim<'_>,
        transfer_gate: &Arc<super::runtime::FileTransferGate>,
    ) -> ObjectEdgeTransferObserver {
        let transfer = claim.transfer();
        let transfer_gate = Arc::clone(transfer_gate);
        let observer = self.upload_state_observer();
        let store = self.store.clone();
        Arc::new(move |sent_bytes| {
            let diagnostic = if transfer_gate.upload_cancel_requested() {
                Some(
                    crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_OBSERVER_CANCEL_REQUESTED,
                )
            } else if !transfer.is_current() {
                Some(crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_OBSERVER_TRANSFER_GENERATION_CLOSED)
            } else {
                None
            };
            if let Some(diagnostic) = diagnostic {
                store.record_failure(
                    crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
                    crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_OBSERVER_CONTEXT,
                    diagnostic,
                );
                return false;
            }
            if transfer.record_sent(sent_bytes) {
                if let Some(observer) = &observer {
                    observer(super::runtime::FileUploadChange::Progress);
                }
            }
            true
        })
    }

    fn update_upload_job_state(
        &self,
        job: StoredFileUploadJob,
        state: FileUploadJobState,
        relay_upload_session_id: Option<String>,
        relay_object_id: Option<String>,
        last_failure: Option<String>,
    ) -> Result<StoredFileUploadJob, FilesRuntimeError> {
        let expected_state = job.state;
        let expected_updated_at_unix_ms = job.updated_at_unix_ms;
        let updated = NewFileUploadJob {
            job_id: job.job_id,
            file_id: job.file_id,
            revision_id: job.revision_id,
            rendition: job.rendition,
            scope_id: job.scope_id,
            relay_upload_session_id,
            relay_object_id,
            retry_count: job.retry_count,
            next_retry_after_unix_ms: None,
            last_failure,
            state,
        };
        let updated = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .update_file_upload_job_if_current(
                updated,
                expected_state,
                expected_updated_at_unix_ms,
            )?
            .ok_or(FilesRuntimeError::Authority(
                FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::StaleFileUploadJob),
            ))?;
        self.notify_upload_state_changed();
        Ok(updated)
    }

    pub(super) fn record_upload_failure(
        &self,
        job: StoredFileUploadJob,
        error: &FilesRuntimeError,
        now_unix_ms: u64,
    ) -> Result<StoredFileUploadJob, FilesRuntimeError> {
        let unchanged = job.clone();
        let (state, next_retry_after_unix_ms) =
            settle_upload_attempt(error, job.retry_count, now_unix_ms);
        Ok(self
            .fail_upload_job_if_current(
                job,
                state,
                next_retry_after_unix_ms,
                error.persisted_reason(),
            )?
            .unwrap_or(unchanged))
    }

    pub(super) fn defer_upload_job_if_current(
        &self,
        job: StoredFileUploadJob,
        next_retry_after_unix_ms: u64,
    ) -> Result<Option<StoredFileUploadJob>, FilesRuntimeError> {
        let expected_updated_at_unix_ms = job.updated_at_unix_ms;
        let deferred = NewFileUploadJob {
            job_id: job.job_id,
            file_id: job.file_id,
            revision_id: job.revision_id,
            rendition: job.rendition,
            scope_id: job.scope_id,
            relay_upload_session_id: job.relay_upload_session_id,
            relay_object_id: job.relay_object_id,
            retry_count: job.retry_count,
            next_retry_after_unix_ms: Some(next_retry_after_unix_ms),
            last_failure: job.last_failure,
            state: FileUploadJobState::FailedRetryable,
        };
        let deferred = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .mark_file_upload_job_failed_if_current(deferred, expected_updated_at_unix_ms)?;
        if deferred.is_some() {
            self.notify_upload_state_changed();
        }
        Ok(deferred)
    }

    pub(super) fn defer_due_upload_jobs(&self, now_unix_ms: u64) -> Result<(), FilesRuntimeError> {
        let due = self
            .list_due_file_upload_job_ids(now_unix_ms)?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        for job in self.list_file_upload_jobs()? {
            if due.contains(&job.job_id) {
                self.defer_upload_job_if_current(
                    job,
                    now_unix_ms.saturating_add(crate::FILE_UPLOAD_MINIMUM_RETRY_DELAY_MS),
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn fail_upload_job_if_current(
        &self,
        job: StoredFileUploadJob,
        state: FileUploadJobState,
        next_retry_after_unix_ms: Option<u64>,
        reason: String,
    ) -> Result<Option<StoredFileUploadJob>, FilesRuntimeError> {
        let expected_updated_at_unix_ms = job.updated_at_unix_ms;
        let retry_count = job.retry_count.saturating_add(1);
        let failed = NewFileUploadJob {
            job_id: job.job_id.clone(),
            file_id: job.file_id,
            revision_id: job.revision_id,
            rendition: job.rendition,
            scope_id: job.scope_id,
            relay_upload_session_id: job.relay_upload_session_id,
            relay_object_id: job.relay_object_id,
            retry_count,
            next_retry_after_unix_ms,
            last_failure: Some(reason),
            state,
        };
        let failed = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .mark_file_upload_job_failed_if_current(failed, expected_updated_at_unix_ms)?;
        if failed.is_some() {
            self.notify_upload_state_changed();
        }
        Ok(failed)
    }

    pub(super) fn reload_upload_job_for_failure(
        &self,
        job: &StoredFileUploadJob,
    ) -> Result<Option<StoredFileUploadJob>, FilesRuntimeError> {
        let Some(latest_job) = self.load_file_upload_job(&job.job_id)? else {
            return Ok(None);
        };
        if matches!(
            latest_job.state,
            FileUploadJobState::PendingQuotaReservation
                | FileUploadJobState::FailedRetryable
                | FileUploadJobState::Uploading
                | FileUploadJobState::Finalizing
        ) {
            Ok(Some(latest_job))
        } else {
            Ok(None)
        }
    }

    pub(super) fn ensure_file_cloud_session_fence_current(
        &self,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        match verifier {
            Some(verifier) => verifier.ensure_current(),
            None => Ok(()),
        }
    }
}

fn valid_revision_part_plan(parts: &[FileRevisionUploadPart], total_size_bytes: u64) -> bool {
    total_size_bytes > 0
        && parts.len() as u64 == total_size_bytes.div_ceil(FILE_REVISION_B2_PART_SIZE_BYTES)
        && parts.iter().enumerate().all(|(index, part)| {
            let Ok(part_number) = u16::try_from(index + 1) else {
                return false;
            };
            part.part_number == part_number && revision_part_matches_plan(part, total_size_bytes)
        })
}

fn valid_missing_revision_parts(parts: &[FileRevisionUploadPart], total_size_bytes: u64) -> bool {
    parts
        .iter()
        .all(|part| revision_part_matches_plan(part, total_size_bytes))
        && parts
            .windows(2)
            .all(|pair| pair[0].part_number < pair[1].part_number)
}

fn revision_part_matches_plan(part: &FileRevisionUploadPart, total_size_bytes: u64) -> bool {
    let Some(part_index) = part.part_number.checked_sub(1).map(u64::from) else {
        return false;
    };
    let Some(expected_offset) = part_index.checked_mul(FILE_REVISION_B2_PART_SIZE_BYTES) else {
        return false;
    };
    if expected_offset >= total_size_bytes {
        return false;
    }
    let expected_size = (total_size_bytes - expected_offset).min(FILE_REVISION_B2_PART_SIZE_BYTES);
    part.ciphertext_offset_bytes == expected_offset && part.stored_size_bytes == expected_size
}

fn ensure_upload_continues(
    transfer_gate: &super::runtime::FileTransferGate,
    claim: &FileUploadClaim<'_>,
    store: &super::FilesStoreHandle,
    context: crate::RuntimeDiagnosticErrorClass,
) -> Result<(), FilesRuntimeError> {
    let diagnostic = if transfer_gate.upload_cancel_requested() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CONTINUE_CANCEL_REQUESTED)
    } else if !claim.is_current() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CONTINUE_CLAIM_GENERATION_CLOSED)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        store.record_failure(
            crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
            context,
            diagnostic,
        );
        return Err(FilesRuntimeError::Authority(
            FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::FileUploadCancelled),
        ));
    }
    Ok(())
}

pub(super) fn upload_store_ticket(
    claim: &FileUploadClaim<'_>,
    store: &super::FilesStoreHandle,
    context: crate::RuntimeDiagnosticErrorClass,
) -> Result<crate::runtime_authority::StoreAccessTicket, FilesRuntimeError> {
    claim.enter_store_access().ok_or_else(|| {
        store.record_failure(
            crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
            context,
            crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_TICKET_STORE_GENERATION_CLOSED,
        );
        FilesRuntimeError::Authority(FilesAuthorityError::RuntimeUnavailable(
            crate::SyncGateRefusal::FileUploadCancelled,
        ))
    })
}

fn wait_for_account_upload_slot(
    transfer_gate: &super::runtime::FileTransferGate,
    claim: &FileUploadClaim<'_>,
    store: &super::FilesStoreHandle,
) -> Result<(), FilesRuntimeError> {
    for _ in 0..ACCOUNT_UPLOAD_SLOT_RECHECK_STEPS {
        ensure_upload_continues(transfer_gate, claim,store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_1)?;
        std::thread::sleep(ACCOUNT_UPLOAD_SLOT_RECHECK_STEP);
    }
    ensure_upload_continues(transfer_gate, claim,store,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_2)
}

fn ensure_upload_completion_claimed(
    transfer_gate: &super::runtime::FileTransferGate,
    store: &super::FilesStoreHandle,
    context: crate::RuntimeDiagnosticErrorClass,
) -> Result<(), FilesRuntimeError> {
    if transfer_gate.claim_upload_completion() {
        return Ok(());
    }
    store.record_failure(
        crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
        context,
        crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_COMPLETION_CLAIM_REFUSED,
    );
    Err(FilesRuntimeError::Authority(
        FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::FileUploadCancelled),
    ))
}

fn upload_attempt_report(error: &FilesRuntimeError) -> facets_sync::AttemptReport {
    use facets_sync::{AttemptReport, ProcessWait, RefusalReason, RetryReason, Wait};
    match error {
        FilesRuntimeError::FileTooLarge { .. } => {
            AttemptReport::NotAllowed(RefusalReason::InvalidBody)
        }
        FilesRuntimeError::Authority(FilesAuthorityError::PublishDenied) => {
            AttemptReport::NotAllowed(RefusalReason::PublishDenied)
        }
        FilesRuntimeError::Authority(_) => {
            AttemptReport::Waiting(Wait::Process(ProcessWait::OwnAuthorityCatchUp))
        }
        FilesRuntimeError::RelayDenied(_) | FilesRuntimeError::QuotaDenied => {
            AttemptReport::RelayRefused
        }
        FilesRuntimeError::Store(_) | FilesRuntimeError::LocalStoreNotOpen { .. } => {
            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure)
        }
        FilesRuntimeError::RemoteObjectStoreUnavailable(_)
        | FilesRuntimeError::RemoteMaterializationUnavailable { .. }
        | FilesRuntimeError::ObjectEdge { .. }
        | FilesRuntimeError::ObjectBroker { .. }
        | FilesRuntimeError::ProviderCleanup { .. }
        | FilesRuntimeError::Io { .. } => AttemptReport::RelayUnreachable,
        FilesRuntimeError::MaterializationInProgress
        | FilesRuntimeError::MissingFileMetadata(_)
        | FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(_)
        | FilesRuntimeError::MissingRelayConfig
        | FilesRuntimeError::StaleQuotaReservation
        | FilesRuntimeError::PathEscape
        | FilesRuntimeError::ShareLink(_) => {
            AttemptReport::NotPrepared(RetryReason::LocalPreparation)
        }
    }
}

fn settle_upload_attempt(
    error: &FilesRuntimeError,
    retry_count: u32,
    now_unix_ms: u64,
) -> (FileUploadJobState, Option<u64>) {
    match facets_sync::settle_attempt(
        upload_attempt_report(error),
        u64::from(retry_count),
        now_unix_ms,
    ) {
        Some(facets_sync::RowSettlement {
            verdict: facets_sync::RowVerdict::Refuse(_),
            ..
        }) => (FileUploadJobState::FailedClosed, None),
        settlement => (
            FileUploadJobState::FailedRetryable,
            settlement.and_then(|settlement| settlement.next_attempt_unix_ms),
        ),
    }
}

pub(super) fn upload_failure_is_retryable(error: &FilesRuntimeError) -> bool {
    settle_upload_attempt(error, 0, 0).0 == FileUploadJobState::FailedRetryable
}

pub(super) fn upload_clock_now_unix_ms() -> Result<u64, FilesRuntimeError> {
    facets_clock_entropy::positive_unix_time_ms().ok_or(FilesRuntimeError::Authority(
        FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::SystemTimeUnavailable,
        )),
    ))
}

pub(super) fn should_preserve_file_job_state(error: &FilesRuntimeError) -> bool {
    matches!(error, FilesRuntimeError::Authority(authority) if *authority != FilesAuthorityError::PublishDenied)
}

pub(crate) fn ensure_cloud_file_revision_within_limit(
    encrypted_revision_size_bytes: u64,
) -> Result<(), FilesRuntimeError> {
    if encrypted_revision_size_bytes > MAX_CLOUD_FILE_REVISION_BYTES as u64 {
        return Err(FilesRuntimeError::FileTooLarge {
            size_bytes: usize::try_from(encrypted_revision_size_bytes).unwrap_or(usize::MAX),
            limit_bytes: MAX_CLOUD_FILE_REVISION_BYTES,
        });
    }
    Ok(())
}
