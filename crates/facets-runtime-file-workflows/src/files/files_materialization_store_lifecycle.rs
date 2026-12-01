use crate::{
    FileAuthorityContext, FileDownloadMaterializationRequest, FileDownloadRequest,
    FileRecoveryOutcome, FilesAuthorityError, FilesRuntimeError, MaterializedFileHandle,
};
use facets_store::{
    recovery_disposition, FileAccessSessionKind, FileAccessSessionState, FileAuthorityState,
    FileJournalStage, FileMaterializationState, FileOperationKind, NewFileAccessSession,
    NewFileMaterializationJournal, NewFileMetadata, StoredFileMaterializationJournal,
};
use std::io::Write;

use super::authority::FileAuthorityNow;

type MaterializationStoreAccess<'a> =
    &'a dyn Fn() -> Result<crate::runtime_authority::StoreAccessTicket, FilesRuntimeError>;

pub(crate) const MATERIALIZATION_PENDING_COMMIT_REASON: &str = "materialization-pending-commit";

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReservedDownloadMaterialization {
    generation: u64,
    staged_relative_path: String,
    materialized_relative_path: String,
}

struct DigestingMaterializationWriter<'a, W> {
    inner: W,
    hasher: facets_crypto::FileContentHasher,
    bytes_written: u64,
    store_access: MaterializationStoreAccess<'a>,
}

impl<'a, W> DigestingMaterializationWriter<'a, W> {
    fn new(inner: W, store_access: MaterializationStoreAccess<'a>) -> Self {
        Self {
            inner,
            hasher: facets_crypto::FileContentHasher::new(),
            bytes_written: 0,
            store_access,
        }
    }

    fn finish(self) -> (W, u64, String) {
        (self.inner, self.bytes_written, self.hasher.finalize_hex())
    }
}

impl<W: Write> Write for DigestingMaterializationWriter<'_, W> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let _store_ticket =
            (self.store_access)().map_err(materialization_store_access_closed_mid_write)?;
        let written = self.inner.write(buffer)?;
        self.hasher.update(&buffer[..written]);
        self.bytes_written = self.bytes_written.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn materialization_store_access_closed_mid_write(_closed: FilesRuntimeError) -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::PermissionDenied)
}

fn remove_materialization_artifact(
    artifact_path: &std::path::Path,
    site: crate::IoFailureSite,
) -> Result<(), FilesRuntimeError> {
    if artifact_path.exists() {
        std::fs::remove_file(artifact_path).map_err(|error| {
            FilesRuntimeError::io("remove-materialization-artifact", error.kind(), site)
        })?;
    }
    Ok(())
}

use super::{
    authority::{
        ensure_existing_file_records_match_materialization, FileMaterializationAuthorityMode,
    },
    FilesRuntime,
};

struct MaterializationAttempt<'a> {
    files: &'a FilesRuntime,
    file_id: String,
    attempt_id: String,
}

impl Drop for MaterializationAttempt<'_> {
    fn drop(&mut self) {
        let mut active = self
            .files
            .materialization_attempts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if active.get(&self.file_id) == Some(&self.attempt_id) {
            active.remove(&self.file_id);
        }
    }
}

impl FilesRuntime {
    pub(super) fn materialize_file_download(
        &self,
        request: FileDownloadRequest,
        context: &FileAuthorityContext,
        store_access: MaterializationStoreAccess<'_>,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        let FileDownloadRequest {
            file_id,
            revision_id,
            scope_id,
            declared_media_type,
            extension_hint,
            plaintext_bytes,
            stale_after_unix_ms,
        } = request;
        let request = FileDownloadMaterializationRequest {
            file_id,
            revision_id,
            scope_id,
            declared_media_type,
            extension_hint,
            plaintext_size_bytes: plaintext_bytes.len() as u64,
            stale_after_unix_ms,
        };
        self.materialize_file_download_streaming(request, context, store_access, authority_now, |writer| {
            writer.write_all(&plaintext_bytes).map_err(|error| {
                FilesRuntimeError::io(
                    "write-materialization-stage",
                    error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleFilesRuntimeMaterializeFileDownloadFailure1)
            })
        })
    }

    pub(super) fn materialize_file_download_streaming<F>(
        &self,
        request: FileDownloadMaterializationRequest,
        context: &FileAuthorityContext,
        store_access: MaterializationStoreAccess<'_>,
        authority_now: FileAuthorityNow<'_>,
        write_plaintext: F,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError>
    where
        F: FnOnce(&mut dyn Write) -> Result<(), FilesRuntimeError>,
    {
        ensure_request_scope_matches_context(&request.scope_id, context)?;
        let setup_store_ticket = store_access()?;
        let attempt = self.begin_materialization_attempt(&request.file_id)?;
        self.ensure_file_download_materialization_authority(
            &request.file_id,
            &request.revision_id,
            context,
            authority_now,
        )?;
        self.ensure_root_directories()?;
        let reservation = self.reserve_download_materialization(
            &request,
            context,
            &attempt.attempt_id,
            authority_now,
        )?;
        for stage in [
            FileJournalStage::Requested,
            FileJournalStage::LeaseAcquired,
            FileJournalStage::FetchingCiphertext,
            FileJournalStage::Verifying,
        ] {
            self.persist_file_journal(NewFileMaterializationJournal {
                stage,
                ..self.journal_base(
                    &request.file_id,
                    &attempt.attempt_id,
                    &request.revision_id,
                    &request.scope_id,
                    FileOperationKind::Download,
                    Some(reservation.staged_relative_path.clone()),
                    Some(reservation.materialized_relative_path.clone()),
                    Some(request.plaintext_size_bytes),
                )
            })?;
        }

        let staged_path = self.resolve_relative_path(&reservation.staged_relative_path)?;
        let materialized_path =
            self.resolve_relative_path(&reservation.materialized_relative_path)?;
        let materialization_session_id = format!(
            "materialization:{}:{:016x}",
            request.file_id, reservation.generation
        );
        let staged = (|| {
            if let Some(parent) = staged_path.parent() {
                crate::platform::ensure_private_directory(parent).map_err(|error| {
                    FilesRuntimeError::io(
                        "create-materialization-stage-dir",
                        error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure1)
                })?;
            }
            self.persist_file_journal(NewFileMaterializationJournal {
                stage: FileJournalStage::Materializing,
                ..self.journal_base(
                    &request.file_id,
                    &attempt.attempt_id,
                    &request.revision_id,
                    &request.scope_id,
                    FileOperationKind::Download,
                    Some(reservation.staged_relative_path.clone()),
                    Some(reservation.materialized_relative_path.clone()),
                    Some(request.plaintext_size_bytes),
                )
            })?;
            self.persist_file_access_session(NewFileAccessSession {
                session_id: materialization_session_id.clone(),
                file_id: request.file_id.clone(),
                revision_id: request.revision_id.clone(),
                scope_id: request.scope_id.clone(),
                session_kind: FileAccessSessionKind::Materialization,
                session_state: FileAccessSessionState::CleanupPending,
                relative_artifact_path: reservation.materialized_relative_path.clone(),
                closure_reason: Some(MATERIALIZATION_PENDING_COMMIT_REASON.to_string()),
            })?;
            self.persist_file_authority_context(
                &request.file_id,
                &request.revision_id,
                context,
                FileAuthorityState::CleanupPending,
                Some(MATERIALIZATION_PENDING_COMMIT_REASON),
                authority_now,
            )?;
            let staged_file =
                crate::platform::create_private_file(&staged_path).map_err(|error| {
                    FilesRuntimeError::io(
                        "write-materialization-stage",
                        error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure2)
                })?;
            drop(setup_store_ticket);
            let mut writer = DigestingMaterializationWriter::new(staged_file, store_access);
            write_plaintext(&mut writer)?;
            let commit_store_ticket = store_access()?;
            writer.flush().map_err(|error| {
                FilesRuntimeError::io(
                    "write-materialization-stage",
                    error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure3)
            })?;
            let (staged_file, plaintext_size_bytes, digest_sha256) = writer.finish();
            drop(staged_file);
            if plaintext_size_bytes != request.plaintext_size_bytes {
                return Err(FilesRuntimeError::Store(
                    facets_store::StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                ));
            }
            if let Some(parent) = materialized_path.parent() {
                crate::platform::ensure_private_directory(parent).map_err(|error| {
                    FilesRuntimeError::io(
                        "create-materialization-live-dir",
                        error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure4)
                })?;
            }
            std::fs::rename(&staged_path, &materialized_path).map_err(|error| {
                FilesRuntimeError::io("promote-materialized-file", error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure5)
            })?;
            Ok::<_, FilesRuntimeError>((plaintext_size_bytes, digest_sha256, commit_store_ticket))
        })();
        let (plaintext_size_bytes, digest_sha256, _commit_store_ticket) = match staged {
            Ok(staged) => staged,
            Err(error) => {
                return Err(match store_access() {
                    Ok(_cleanup_store_ticket) => {
                        self.cleanup_failed_download_materialization(
                            &request,
                            &attempt.attempt_id,
                            &staged_path,
                            &materialization_session_id,
                        )?;
                        error
                    }
                    Err(closed) => {
                        remove_materialization_artifact(&staged_path,crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingRemoveMaterializationArtifact1)?;
                        closed
                    }
                });
            }
        };
        self.persist_file_metadata(
            &request.file_id,
            &request.revision_id,
            &request.scope_id,
            request.declared_media_type.clone(),
            request.extension_hint.clone(),
            FileMaterializationState::Materialized,
            Some(plaintext_size_bytes),
            Some(digest_sha256.clone()),
            Some(reservation.materialized_relative_path.clone()),
            Some(reservation.generation),
            request.stale_after_unix_ms,
        )?;
        self.persist_file_access_session(NewFileAccessSession {
            session_id: materialization_session_id.clone(),
            file_id: request.file_id.clone(),
            revision_id: request.revision_id.clone(),
            scope_id: request.scope_id.clone(),
            session_kind: FileAccessSessionKind::Materialization,
            session_state: FileAccessSessionState::Active,
            relative_artifact_path: reservation.materialized_relative_path.clone(),
            closure_reason: None,
        })?;
        let authority_error =
            match self.restore_materialization_authority_after_cleanup(&request.file_id) {
                Ok(true) => None,
                Ok(false) => Some(FilesRuntimeError::Authority(
                    FilesAuthorityError::InvalidFileAuthority,
                )),
                Err(error) => Some(error),
            };
        if let Some(error) = authority_error {
            self.cleanup_failed_download_materialization(
                &request,
                &attempt.attempt_id,
                &materialized_path,
                &materialization_session_id,
            )?;
            return Err(error);
        }
        self.persist_file_journal(NewFileMaterializationJournal {
            stage: FileJournalStage::Materialized,
            ..self.journal_base(
                &request.file_id,
                &attempt.attempt_id,
                &request.revision_id,
                &request.scope_id,
                FileOperationKind::Download,
                None,
                Some(reservation.materialized_relative_path.clone()),
                Some(plaintext_size_bytes),
            )
        })?;
        self.delete_file_journal_attempt(&request.file_id, &attempt.attempt_id)?;
        self.clear_file_restore_pending_revalidation(&request.file_id)?;

        Ok(MaterializedFileHandle {
            file_id: request.file_id,
            revision_id: request.revision_id,
            absolute_path: materialized_path,
            relative_path: reservation.materialized_relative_path,
            digest_sha256,
            plaintext_size_bytes,
        })
    }

    fn cleanup_failed_download_materialization(
        &self,
        request: &FileDownloadMaterializationRequest,
        attempt_id: &str,
        artifact_path: &std::path::Path,
        materialization_session_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        remove_materialization_artifact(artifact_path,crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleCleanupFailedDownloadMaterializationRemoveMaterializationArtifact1)?;
        self.delete_file_access_session(materialization_session_id)?;
        self.delete_file_journal_attempt(&request.file_id, attempt_id)?;
        self.reset_metadata_after_cleanup(&request.file_id)?;
        self.restore_materialization_authority_after_cleanup(&request.file_id)?;
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_recover_file_materializations(
        &self,
    ) -> Result<FileRecoveryOutcome, FilesRuntimeError> {
        self.recover_file_materializations()
    }

    pub(crate) fn recover_file_materializations(
        &self,
    ) -> Result<FileRecoveryOutcome, FilesRuntimeError> {
        self.ensure_root_directories()?;
        self.remove_backup_restore_staging_residue()?;
        self.store
            .files_store_handle_lock()?
            .discard_abandoned_file_ingest_staging()?;
        let mut outcome = FileRecoveryOutcome::default();
        outcome.defer_plaintext_removal(
            crate::RuntimeDiagnosticStage::REVOKED_SCOPE_PLAINTEXT_CLEANUP,
            self.recover_revoked_scope_plaintext(),&self.store,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_1)?;

        for session in self.list_file_access_sessions()? {
            if session.session_state == FileAccessSessionState::CleanupPending {
                self.drain_recovered_access_session(&session, &mut outcome)?;
            }
        }

        let journals = self.list_file_journals()?;
        for journal in journals {
            let metadata = self.load_file_metadata_unchecked(&journal.file_id)?;
            let staged_exists = journal
                .staged_relative_path
                .as_deref()
                .map(|path| self.resolve_relative_path(path))
                .transpose()?
                .is_some_and(|path| path.exists());
            let materialized_exists = journal
                .materialized_relative_path
                .as_deref()
                .map(|path| self.resolve_relative_path(path))
                .transpose()?
                .is_some_and(|path| path.exists());
            match recovery_disposition(
                metadata.as_ref(),
                &journal,
                staged_exists,
                materialized_exists,
            ) {
                facets_store::FileRecoveryDisposition::Resume => {
                    outcome.resumed_file_ids.push(journal.file_id.clone());
                }
                facets_store::FileRecoveryDisposition::Purge => {
                    if !outcome.defer_plaintext_removal(
                        crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,
                        self.remove_journal_residue(&journal,(crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsJournalStaged1,crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsJournalMaterialized1)),&self.store,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_2)? {
                        continue;
                    }
                    self.delete_file_journal(&journal.file_id)?;
                    self.reset_metadata_after_cleanup(&journal.file_id)?;
                    self.mark_cleanup_pending_authority(
                        &journal.file_id,
                        "restart-purged-stale-session",
                    )?;
                    outcome.purged_file_ids.push(journal.file_id);
                }
                facets_store::FileRecoveryDisposition::KeepMaterialized => {
                    self.delete_file_journal(&journal.file_id)?;
                }
                facets_store::FileRecoveryDisposition::ResetMetadata => {
                    self.delete_file_journal(&journal.file_id)?;
                    self.reset_metadata_after_cleanup(&journal.file_id)?;
                    self.mark_cleanup_pending_authority(
                        &journal.file_id,
                        "restart-reset-materialization-metadata",
                    )?;
                    outcome.reset_file_ids.push(journal.file_id);
                }
            }
        }

        for record in self.list_file_authority_records()? {
            if record.authority_state != FileAuthorityState::Active {
                let mut purged = false;
                if let Some(metadata) = self.load_file_metadata_unchecked(&record.file_id)? {
                    if let Some(relative_path) = metadata.materialized_relative_path.as_deref() {
                        if !outcome.defer_plaintext_removal(
                            crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,
                            self.remove_relative_plaintext_file(
                                relative_path,
                                "remove-unauthorized-materialization",crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsRemovePlaintext1),&self.store,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_3)? {
                            continue;
                        }
                    }
                    self.reset_metadata_after_cleanup(&record.file_id)?;
                    purged = true;
                }
                if !self.drain_recovered_file_access_sessions(&record.file_id, &mut outcome)? {
                    continue;
                }
                self.restore_materialization_authority_after_cleanup(&record.file_id)?;
                if purged && !outcome.purged_file_ids.contains(&record.file_id) {
                    outcome.purged_file_ids.push(record.file_id.clone());
                }
            }
        }

        for metadata in self.list_file_metadata()? {
            if metadata.materialization_state == FileMaterializationState::Materialized
                && self
                    .load_file_authority_record(&metadata.file_id)
                    .map_err(FilesRuntimeError::Authority)?
                    .is_none()
            {
                if let Some(relative_path) = metadata.materialized_relative_path.as_deref() {
                    if !outcome.defer_plaintext_removal(
                        crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,
                        self.remove_relative_plaintext_file(
                            relative_path,
                            "remove-materialized-file-without-authority",crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsRemovePlaintext2),&self.store,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_4)? {
                        continue;
                    }
                }
                if !self.drain_recovered_file_access_sessions(&metadata.file_id, &mut outcome)? {
                    continue;
                }
                self.reset_metadata_after_cleanup(&metadata.file_id)?;
                if !outcome.purged_file_ids.contains(&metadata.file_id) {
                    outcome.purged_file_ids.push(metadata.file_id.clone());
                }
                continue;
            }
            if metadata.materialization_state == FileMaterializationState::Materialized
                && metadata
                    .materialized_relative_path
                    .as_deref()
                    .map(|path| self.resolve_relative_path(path))
                    .transpose()?
                    .is_some_and(|path| !path.exists())
            {
                self.reset_metadata_after_cleanup(&metadata.file_id)?;
                outcome.reset_file_ids.push(metadata.file_id);
            }
        }

        Ok(outcome)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_load_file_metadata(
        &self,
        file_id: &str,
    ) -> Result<Option<facets_store::StoredFileMetadata>, FilesRuntimeError> {
        self.load_file_metadata(file_id)
    }

    pub(crate) fn load_file_metadata(
        &self,
        file_id: &str,
    ) -> Result<Option<facets_store::StoredFileMetadata>, FilesRuntimeError> {
        self.load_file_metadata_unchecked(file_id)
    }

    fn load_file_metadata_unchecked(
        &self,
        file_id: &str,
    ) -> Result<Option<facets_store::StoredFileMetadata>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_metadata(file_id)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn list_file_metadata(
        &self,
    ) -> Result<Vec<facets_store::StoredFileMetadata>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_metadata()
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_delete_file_metadata(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.delete_file_metadata(file_id)
    }

    pub(crate) fn delete_file_metadata(&self, file_id: &str) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .delete_file_metadata(file_id)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_list_file_journals(
        &self,
    ) -> Result<Vec<StoredFileMaterializationJournal>, FilesRuntimeError> {
        self.list_file_journals()
    }

    pub(crate) fn list_file_journals(
        &self,
    ) -> Result<Vec<StoredFileMaterializationJournal>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_materialization_journals()
            .map_err(FilesRuntimeError::from)
    }

    fn begin_materialization_attempt(
        &self,
        file_id: &str,
    ) -> Result<MaterializationAttempt<'_>, FilesRuntimeError> {
        let attempt_id = format!("attempt-{}", super::unique_session_suffix());
        {
            let mut active = self
                .materialization_attempts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if active.contains_key(file_id) {
                return Err(FilesRuntimeError::MaterializationInProgress);
            }
            active.insert(file_id.to_string(), attempt_id.clone());
        }
        let attempt = MaterializationAttempt {
            files: self,
            file_id: file_id.to_string(),
            attempt_id,
        };
        let previous = self
            .store
            .files_store_handle_lock()?
            .load_file_materialization_journal(file_id)?;
        if let Some(previous) = previous {
            let committed = previous.stage == FileJournalStage::Materialized
                || self
                    .load_file_metadata_unchecked(file_id)?
                    .is_some_and(|metadata| {
                        metadata.materialization_state == FileMaterializationState::Materialized
                            && metadata.materialized_relative_path
                                == previous.materialized_relative_path
                    });
            if committed {
                self.remove_staged_residue(&previous)?;
            } else {
                self.remove_journal_residue(&previous,(crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleBeginMaterializationAttemptJournalStaged1,crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleBeginMaterializationAttemptJournalMaterialized1))?;
                self.delete_file_access_sessions_for_file(file_id)?;
            }
            self.delete_file_journal_attempt(file_id, &previous.attempt_id)?;
        }
        Ok(attempt)
    }

    fn delete_file_journal_attempt(
        &self,
        file_id: &str,
        attempt_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .delete_file_materialization_journal_attempt(file_id, attempt_id)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_delete_file_journal(&self, file_id: &str) -> Result<(), FilesRuntimeError> {
        self.delete_file_journal(file_id)
    }

    pub(crate) fn delete_file_journal(&self, file_id: &str) -> Result<(), FilesRuntimeError> {
        self.store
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
            .delete_file_materialization_journal(file_id)
            .map_err(FilesRuntimeError::from)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "each argument is one persisted file-metadata column"
    )]
    #[cfg(feature = "test-support")]
    pub fn test_support_persist_file_metadata(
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
    ) -> Result<facets_store::StoredFileMetadata, FilesRuntimeError> {
        self.persist_file_metadata(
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

    pub(crate) fn persist_file_metadata(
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
    ) -> Result<facets_store::StoredFileMetadata, FilesRuntimeError> {
        let mut store = self.store.files_store_handle_lock()?;
        let existing = store.load_file_metadata(file_id)?;
        let generation = materialization_generation
            .or_else(|| {
                existing
                    .as_ref()
                    .map(|stored| stored.materialization_generation)
            })
            .unwrap_or(1);
        let revoked_at_unix_ms = existing.and_then(|stored| stored.revoked_at_unix_ms);
        store
            .upsert_file_metadata(NewFileMetadata {
                file_id: file_id.to_string(),
                revision_id: revision_id.to_string(),
                scope_id: scope_id.clone(),
                declared_media_type,
                extension_hint,
                materialization_state,
                plaintext_size_bytes,
                materialization_digest_sha256,
                materialized_relative_path,
                materialization_generation: generation,
                stale_after_unix_ms,
                revoked_at_unix_ms,
            })
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_persist_file_journal(
        &self,
        journal: NewFileMaterializationJournal,
    ) -> Result<(), FilesRuntimeError> {
        self.persist_file_journal(journal)
    }

    pub(crate) fn persist_file_journal(
        &self,
        journal: NewFileMaterializationJournal,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .upsert_file_materialization_journal(journal)
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn persist_file_access_session(
        &self,
        session: NewFileAccessSession,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .upsert_file_access_session(session)
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_list_file_access_sessions(
        &self,
    ) -> Result<Vec<facets_store::StoredFileAccessSession>, FilesRuntimeError> {
        self.list_file_access_sessions()
    }

    pub(crate) fn list_file_access_sessions(
        &self,
    ) -> Result<Vec<facets_store::StoredFileAccessSession>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_access_sessions()
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn delete_file_access_session(
        &self,
        session_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .delete_file_access_session(session_id)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_list_file_authority_records(
        &self,
    ) -> Result<Vec<facets_store::StoredFileAuthorityRecord>, FilesRuntimeError> {
        self.list_file_authority_records()
    }

    pub(crate) fn list_file_authority_records(
        &self,
    ) -> Result<Vec<facets_store::StoredFileAuthorityRecord>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .list_file_authority_records()
            .map_err(FilesRuntimeError::from)
    }

    fn mark_cleanup_pending_authority(
        &self,
        file_id: &str,
        cleanup_reason: &str,
    ) -> Result<(), FilesRuntimeError> {
        let Some(record) = self
            .load_file_authority_record(file_id)
            .map_err(FilesRuntimeError::Authority)?
        else {
            return Ok(());
        };
        if record.authority_state != FileAuthorityState::Active {
            return Ok(());
        }
        self.store
            .files_store_handle_lock()?
            .update_file_authority_record_if_current(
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
                    authority_state: FileAuthorityState::CleanupPending,
                    cleanup_reason: Some(cleanup_reason.to_string()),
                },
                record.authority_state,
                record.updated_at_unix_ms,
            )
            .and_then(|updated| updated.ok_or(facets_store::StoreError::InvalidFileAuthorityState))
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }

    fn restore_materialization_authority_after_cleanup(
        &self,
        file_id: &str,
    ) -> Result<bool, FilesRuntimeError> {
        let Some(record) = self
            .load_file_authority_record(file_id)
            .map_err(FilesRuntimeError::Authority)?
        else {
            return Ok(false);
        };
        if record.authority_state != FileAuthorityState::CleanupPending
            || record.cleanup_reason.as_deref() != Some(MATERIALIZATION_PENDING_COMMIT_REASON)
        {
            return Ok(false);
        }
        self.store
            .files_store_handle_lock()?
            .update_file_authority_record_if_current(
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
                    authority_state: FileAuthorityState::Active,
                    cleanup_reason: None,
                },
                record.authority_state,
                record.updated_at_unix_ms,
            )
            .and_then(|updated| updated.ok_or(facets_store::StoreError::InvalidFileAuthorityState))
            .map(|_| true)
            .map_err(FilesRuntimeError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_journal_base(
        &self,
        file_id: &str,
        attempt_id: &str,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
        operation_kind: FileOperationKind,
        staged_relative_path: Option<String>,
        materialized_relative_path: Option<String>,
        plaintext_size_bytes: Option<u64>,
    ) -> NewFileMaterializationJournal {
        self.journal_base(
            file_id,
            attempt_id,
            revision_id,
            scope_id,
            operation_kind,
            staged_relative_path,
            materialized_relative_path,
            plaintext_size_bytes,
        )
    }

    pub(crate) fn journal_base(
        &self,
        file_id: &str,
        attempt_id: &str,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
        operation_kind: FileOperationKind,
        staged_relative_path: Option<String>,
        materialized_relative_path: Option<String>,
        plaintext_size_bytes: Option<u64>,
    ) -> NewFileMaterializationJournal {
        NewFileMaterializationJournal {
            file_id: file_id.to_string(),
            attempt_id: attempt_id.to_string(),
            revision_id: revision_id.to_string(),
            scope_id: scope_id.clone(),
            operation_kind,
            stage: FileJournalStage::Failed,
            staged_relative_path,
            materialized_relative_path,
            plaintext_size_bytes,
            failure_reason: None,
        }
    }

    fn reserve_download_materialization(
        &self,
        request: &FileDownloadMaterializationRequest,
        context: &FileAuthorityContext,
        attempt_id: &str,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<ReservedDownloadMaterialization, FilesRuntimeError> {
        let staged_relative_path = self.staging_relative_path(
            &request.file_id,
            &request.revision_id,
            request.extension_hint.as_deref(),
            attempt_id,
        );
        let mut store = self.store.files_store_handle_lock()?;
        let existing = store.load_file_metadata(&request.file_id)?;
        let manifest = store.load_file_manifest_row(&request.file_id)?;
        let authority = store.load_file_authority_record(&request.file_id)?;
        let restore = store.load_file_restore_record(&request.file_id)?;
        ensure_existing_file_records_match_materialization(
            existing.as_ref(),
            manifest.as_ref(),
            authority.as_ref(),
            restore.as_ref(),
            &request.file_id,
            &request.revision_id,
            context,
            FileMaterializationAuthorityMode::Download,
        )?;
        authority_now(&mut store, context)?;
        let generation = existing
            .as_ref()
            .map_or(0, |stored| stored.materialization_generation)
            .saturating_add(1)
            .max(1);
        let materialized_relative_path = self.materialized_relative_path(
            &request.file_id,
            generation,
            request.extension_hint.as_deref(),
        );

        store
            .upsert_file_metadata(NewFileMetadata {
                file_id: request.file_id.clone(),
                revision_id: request.revision_id.clone(),
                scope_id: request.scope_id.clone(),
                declared_media_type: request.declared_media_type.clone(),
                extension_hint: request.extension_hint.clone(),
                materialization_state: FileMaterializationState::NotMaterialized,
                plaintext_size_bytes: None,
                materialization_digest_sha256: None,
                materialized_relative_path: None,
                materialization_generation: generation,
                stale_after_unix_ms: request.stale_after_unix_ms,
                revoked_at_unix_ms: existing.and_then(|stored| stored.revoked_at_unix_ms),
            })
            .map_err(FilesRuntimeError::from)?;

        Ok(ReservedDownloadMaterialization {
            generation,
            staged_relative_path,
            materialized_relative_path,
        })
    }

    fn remove_staged_residue(
        &self,
        journal: &StoredFileMaterializationJournal,
    ) -> Result<(), FilesRuntimeError> {
        let Some(relative_path) = journal.staged_relative_path.as_deref() else {
            return Ok(());
        };
        let absolute_path = self.resolve_relative_path(relative_path)?;
        if absolute_path.exists() {
            std::fs::remove_file(&absolute_path).map_err(|error| {
                FilesRuntimeError::io("remove-journal-residue", error.kind(),crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleRemoveStagedResidueFailure1)
            })?;
        }
        Ok(())
    }

    pub(crate) fn remove_journal_residue(
        &self,
        journal: &StoredFileMaterializationJournal,
        sites: (crate::IoFailureSite, crate::IoFailureSite),
    ) -> Result<(), FilesRuntimeError> {
        for (relative_path, site) in [
            (journal.staged_relative_path.as_deref(), sites.0),
            (journal.materialized_relative_path.as_deref(), sites.1),
        ]
        .into_iter()
        .filter_map(|(relative_path, site)| {
            relative_path.map(|relative_path| (relative_path, site))
        }) {
            self.remove_relative_plaintext_file(relative_path, "remove-journal-residue", site)?;
        }
        Ok(())
    }

    fn drain_recovered_file_access_sessions(
        &self,
        file_id: &str,
        outcome: &mut FileRecoveryOutcome,
    ) -> Result<bool, FilesRuntimeError> {
        let mut drained = true;
        for session in self.list_file_access_sessions()? {
            if session.file_id == file_id {
                drained &= self.drain_recovered_access_session(&session, outcome)?;
            }
        }
        Ok(drained)
    }

    fn drain_recovered_access_session(
        &self,
        session: &facets_store::StoredFileAccessSession,
        outcome: &mut FileRecoveryOutcome,
    ) -> Result<bool, FilesRuntimeError> {
        if !outcome.defer_plaintext_removal(
            crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,
            self.remove_access_session_artifact(session, "remove-recovery-artifact",crate::IoFailureSite::FilesIoFilesMaterializationStoreLifecycleDrainRecoveredAccessSessionRemoveAccessArtifact1),&self.store,crate::RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_DRAIN_RECOVERED_ACCESS_SESSION_1)? {
            return Ok(false);
        }
        self.delete_file_access_session(&session.session_id)?;
        Ok(true)
    }

    pub(crate) fn remove_relative_plaintext_file(
        &self,
        relative_path: &str,
        operation: &'static str,
        site: crate::IoFailureSite,
    ) -> Result<(), FilesRuntimeError> {
        let absolute_path = self.resolve_relative_path(relative_path)?;
        if absolute_path.exists() {
            std::fs::remove_file(&absolute_path)
                .map_err(|error| FilesRuntimeError::io(operation, error.kind(), site))?;
        }
        Ok(())
    }

    pub(crate) fn reset_metadata_after_cleanup(
        &self,
        file_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        let Some(metadata) = self.load_file_metadata_unchecked(file_id)? else {
            return Ok(());
        };
        self.store
            .files_store_handle_lock()?
            .upsert_file_metadata(NewFileMetadata {
                file_id: metadata.file_id,
                revision_id: metadata.revision_id,
                scope_id: metadata.scope_id,
                declared_media_type: metadata.declared_media_type,
                extension_hint: metadata.extension_hint,
                materialization_state: FileMaterializationState::NotMaterialized,
                plaintext_size_bytes: None,
                materialization_digest_sha256: None,
                materialized_relative_path: None,
                materialization_generation: metadata.materialization_generation,
                stale_after_unix_ms: None,
                revoked_at_unix_ms: metadata.revoked_at_unix_ms,
            })
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }
}

fn ensure_request_scope_matches_context(
    request_scope_id: &facets_sync::ScopeId,
    context: &FileAuthorityContext,
) -> Result<(), FilesRuntimeError> {
    if *request_scope_id != context.grant().scope_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}
