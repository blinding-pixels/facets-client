use crate::FilesRuntimeError;
use facets_store::{
    FileAccessSessionState, FileAuthorityState, FileUploadJobState, NewFileUploadJob,
};

use super::types::defer_failed_plaintext_removal;
use super::FilesRuntime;

const REVOKED_UPLOAD_JOB_FAILURE_RETRY_LIMIT: usize = 4;

impl FilesRuntime {
    pub(super) fn recover_revoked_scope_plaintext(&self) -> Result<(), FilesRuntimeError> {
        let grants = {
            let mut store = self.store.files_store_handle_lock()?;
            let mut grants = std::collections::BTreeSet::new();
            for record in store.list_file_authority_records()? {
                if store.space_grant_is_revoked(
                    &record.vault_id,
                    &record.scope_id,
                    &record.stream_id,
                )? {
                    grants.insert((record.vault_id, record.scope_id, record.stream_id));
                }
            }
            grants
        };
        let mut deferred_removal: Option<FilesRuntimeError> = None;
        for (vault_id, scope_id, stream_id) in grants {
            defer_failed_plaintext_removal(
                self.cleanup_file_plaintext_for_scope_and_grant(
                    Some(&scope_id),
                    Some((&vault_id, &stream_id)),
                    FileAuthorityState::WorkspaceGrantRevoked,
                    "membership-self-removed",
                ),
                &mut deferred_removal,&self.store,crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_REVOKED_SCOPE_PLAINTEXT_1)?;
        }
        deferred_removal.map_or(Ok(()), Err)
    }

    pub(crate) fn retry_revoked_scope_plaintext_cleanup(&self) -> Result<(), FilesRuntimeError> {
        let mut residue = std::collections::BTreeSet::new();
        residue.extend(
            self.list_file_access_sessions()?
                .into_iter()
                .map(|session| session.file_id),
        );
        residue.extend(
            self.list_file_metadata()?
                .into_iter()
                .filter(|metadata| {
                    metadata.materialization_state
                        == facets_store::FileMaterializationState::Materialized
                        || metadata.materialized_relative_path.is_some()
                })
                .map(|metadata| metadata.file_id),
        );
        residue.extend(
            self.list_file_journals()?
                .into_iter()
                .map(|journal| journal.file_id),
        );
        if residue.is_empty() {
            return Ok(());
        }
        let revoked_residue = {
            let mut store = self.store.files_store_handle_lock()?;
            let mut revoked_residue = false;
            for record in store.list_file_authority_records()? {
                if residue.contains(&record.file_id)
                    && store.space_grant_is_revoked(
                        &record.vault_id,
                        &record.scope_id,
                        &record.stream_id,
                    )?
                {
                    revoked_residue = true;
                    break;
                }
            }
            revoked_residue
        };
        if revoked_residue {
            self.recover_revoked_scope_plaintext()?;
        }
        Ok(())
    }

    pub(crate) fn cleanup_all_file_plaintext(
        &self,
        authority_state: FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), FilesRuntimeError> {
        self.cleanup_file_plaintext_for_scope(None, authority_state, cleanup_reason)
    }

    pub(crate) fn cleanup_file_plaintext_for_scope(
        &self,
        scope_id: Option<&facets_sync::ScopeId>,
        authority_state: FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), FilesRuntimeError> {
        self.cleanup_file_plaintext_for_scope_and_grant(
            scope_id,
            None,
            authority_state,
            cleanup_reason,
        )
    }

    fn cleanup_file_plaintext_for_scope_and_grant(
        &self,
        scope_id: Option<&facets_sync::ScopeId>,
        grant: Option<(&str, &str)>,
        authority_state: FileAuthorityState,
        cleanup_reason: &'static str,
    ) -> Result<(), FilesRuntimeError> {
        self.ensure_root_directories()?;
        let records = self
            .list_file_authority_records()?
            .into_iter()
            .filter(|record| {
                scope_id.is_none_or(|scope_id| record.scope_id == *scope_id)
                    && grant.is_none_or(|(vault_id, stream_id)| {
                        record.vault_id == vault_id && record.stream_id == stream_id
                    })
            })
            .collect::<Vec<_>>();
        let file_ids = records
            .iter()
            .map(|record| record.file_id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let matches_file = |file_id: &str, file_scope_id: &facets_sync::ScopeId| {
            scope_id.is_none_or(|scope_id| file_scope_id == scope_id)
                && (grant.is_none() || file_ids.contains(file_id))
        };
        let mut first_failure: Option<FilesRuntimeError> = None;
        let mut deferred_removal: Option<FilesRuntimeError> = None;
        let sessions = self.list_file_access_sessions()?;
        for session in sessions {
            if !matches_file(&session.file_id, &session.scope_id) {
                continue;
            }
            self.persist_file_access_session(facets_store::NewFileAccessSession {
                session_id: session.session_id.clone(),
                file_id: session.file_id.clone(),
                revision_id: session.revision_id.clone(),
                scope_id: session.scope_id.clone(),
                session_kind: session.session_kind,
                session_state: FileAccessSessionState::CleanupPending,
                relative_artifact_path: session.relative_artifact_path.clone(),
                closure_reason: Some(cleanup_reason.to_string()),
            })?;
            if !defer_failed_plaintext_removal(
                self.remove_access_session_artifact(&session, "cleanup-visible-file",crate::IoFailureSite::FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantRemoveAccessArtifact1),
                &mut deferred_removal,&self.store,crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_1)? {
                continue;
            }
            self.delete_file_access_session(&session.session_id)?;
        }

        for metadata in self.list_file_metadata()? {
            if !matches_file(&metadata.file_id, &metadata.scope_id) {
                continue;
            }
            if metadata.materialization_state
                == facets_store::FileMaterializationState::Materialized
                || metadata.materialized_relative_path.is_some()
            {
                if let Some(relative_path) = metadata.materialized_relative_path.as_deref() {
                    if !defer_failed_plaintext_removal(
                        self.remove_relative_plaintext_file(
                            relative_path,
                            "cleanup-materialized-file",crate::IoFailureSite::FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantRemovePlaintext1),
                        &mut deferred_removal,&self.store,crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_2)? {
                        continue;
                    }
                }
                self.reset_metadata_after_cleanup(&metadata.file_id)?;
            }
        }

        if matches!(
            authority_state,
            FileAuthorityState::WorkspaceGrantRevoked
                | FileAuthorityState::MemberRevoked
                | FileAuthorityState::DeviceRevoked
        ) {
            for job in self.list_file_upload_jobs()?.into_iter().filter(|job| {
                matches_file(&job.file_id, &job.scope_id)
                    && matches!(
                        job.state,
                        FileUploadJobState::PendingQuotaReservation
                            | FileUploadJobState::Uploading
                            | FileUploadJobState::Finalizing
                            | FileUploadJobState::FailedRetryable
                    )
            }) {
                let mut candidate = job;
                let mut attempts = 0;
                loop {
                    let failed = NewFileUploadJob {
                        job_id: candidate.job_id.clone(),
                        file_id: candidate.file_id.clone(),
                        revision_id: candidate.revision_id.clone(),
                        rendition: candidate.rendition,
                        scope_id: candidate.scope_id.clone(),
                        relay_upload_session_id: candidate.relay_upload_session_id.clone(),
                        relay_object_id: candidate.relay_object_id.clone(),
                        retry_count: candidate.retry_count,
                        next_retry_after_unix_ms: None,
                        last_failure: Some(cleanup_reason.to_string()),
                        state: FileUploadJobState::FailedClosed,
                    };
                    let settled = self
                        .store
                        .files_store_handle_lock()
                        .map_err(|error| {
                            self.store.diagnostics().record_store_error_causes(
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                &error,
                            );
                            facets_store::StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            }
                        })?
                        .mark_file_upload_job_failed_if_current(
                            failed,
                            candidate.updated_at_unix_ms,
                        )?;
                    if settled.is_some() {
                        break;
                    }
                    attempts += 1;
                    if attempts >= REVOKED_UPLOAD_JOB_FAILURE_RETRY_LIMIT {
                        self.store.record_failure(crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SETTLEMENT_RETRY_LIMIT,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&facets_store::StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
                        if first_failure.is_none() {
                            first_failure = Some(
                                facets_store::StoreError::InvalidFileMaterializationState {
                                    cause: facets_store::StoreFileMaterializationCause::Direct,
                                }
                                .into(),
                            );
                        }
                        break;
                    }
                    match self.reload_upload_job_for_failure(&candidate)? {
                        Some(latest) => candidate = latest,
                        None => break,
                    }
                }
            }
            for journal in self.list_file_journals()? {
                if !matches_file(&journal.file_id, &journal.scope_id) {
                    continue;
                }
                if !defer_failed_plaintext_removal(
                    self.remove_journal_residue(&journal,(crate::IoFailureSite::FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantJournalStaged1,crate::IoFailureSite::FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantJournalMaterialized1)),
                    &mut deferred_removal,&self.store,crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_3)? {
                    continue;
                }
                self.delete_file_journal(&journal.file_id)?;
                self.reset_metadata_after_cleanup(&journal.file_id)?;
            }
        }

        drop(file_ids);
        {
            let mut store = self.store.files_store_handle_lock().map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                {
                    facets_store::StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                }
            })?;
            for record in records {
                let expected_state = record.authority_state;
                let expected_updated_at_unix_ms = record.updated_at_unix_ms;
                let updated = store.update_file_authority_record_if_current(
                    facets_store::NewFileAuthorityRecord {
                        file_id: record.file_id,
                        revision_id: record.revision_id,
                        vault_id: record.vault_id,
                        account_subject: record.account_subject,
                        device_binding_id: record.device_binding_id,
                        space_id: record.space_id,
                        scope_id: record.scope_id,
                        stream_id: record.stream_id,
                        accepted_epoch: record.accepted_epoch,
                        authority_state,
                        cleanup_reason: Some(cleanup_reason.to_string()),
                    },
                    expected_state,
                    expected_updated_at_unix_ms,
                )?;
                if updated.is_none() {
                    self.store.record_failure(crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_AUTHORITY_UPDATE_MISSING,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&facets_store::StoreError::InvalidFileAuthorityState));
                    if first_failure.is_none() {
                        first_failure =
                            Some(facets_store::StoreError::InvalidFileAuthorityState.into());
                    }
                }
            }
        }

        match first_failure.or(deferred_removal) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub fn recover_file_upload_jobs(
        &self,
    ) -> Result<crate::FileRecoveryOutcome, FilesRuntimeError> {
        let jobs = self.list_file_upload_jobs()?;
        let mut outcome = crate::FileRecoveryOutcome::default();
        for job in jobs {
            match job.state {
                FileUploadJobState::PendingQuotaReservation
                | FileUploadJobState::Uploading
                | FileUploadJobState::Finalizing => {
                    let expected_updated_at_unix_ms = job.updated_at_unix_ms;
                    let failed = NewFileUploadJob {
                        job_id: job.job_id.clone(),
                        file_id: job.file_id.clone(),
                        revision_id: job.revision_id,
                        rendition: job.rendition,
                        scope_id: job.scope_id,
                        relay_upload_session_id: job.relay_upload_session_id,
                        relay_object_id: job.relay_object_id,
                        retry_count: job.retry_count.saturating_add(1),
                        next_retry_after_unix_ms: None,
                        last_failure: Some("restart-retry-required".to_string()),
                        state: FileUploadJobState::FailedRetryable,
                    };
                    let updated = self
                        .store
                        .files_store_handle_lock()
                        .map_err(|error| {
                            self.store.diagnostics().record_store_error_causes(
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                &error,
                            );
                            facets_store::StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            }
                        })?
                        .mark_file_upload_job_failed_if_current(
                            failed,
                            expected_updated_at_unix_ms,
                        )?;
                    if updated.is_some() {
                        outcome.resumed_file_ids.push(job.file_id);
                    }
                }
                FileUploadJobState::Completed
                | FileUploadJobState::FailedRetryable
                | FileUploadJobState::FailedClosed => {}
            }
        }
        for tombstone in self
            .store
            .files_store_handle_lock()?
            .list_file_manifest_tombstones()?
        {
            if tombstone.state == facets_store::FileManifestTombstoneState::DeletePending {
                if let facets_store::FileManifestTombstoneTarget::Revision(revision) =
                    &tombstone.target
                {
                    outcome.reset_file_ids.push(revision.file_id.clone());
                }
            }
        }
        Ok(outcome)
    }
}
