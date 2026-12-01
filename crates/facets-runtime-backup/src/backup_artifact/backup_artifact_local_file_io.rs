use super::{DataBackupArtifactError, DataBackupArtifactSummary, DataBackupArtifactWriteRequest};
use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use std::{
    fs::OpenOptions,
    io::{Seek, SeekFrom},
    path::{Path, PathBuf},
};

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub fn write_local_data_backup_artifact_to_path<W>(
        &self,
        request: DataBackupArtifactWriteRequest,
        destination: &Path,
        recovery_phrase_words: &[(usize, W)],
    ) -> Result<DataBackupArtifactSummary, DataBackupArtifactError>
    where
        W: AsRef<str>,
    {
        self.verify_local_backup_recovery_phrase(recovery_phrase_words)?;
        self.write_data_backup_artifact_to_path(request, destination)
    }

    pub(crate) fn write_data_backup_artifact_to_path(
        &self,
        request: DataBackupArtifactWriteRequest,
        destination: &Path,
    ) -> Result<DataBackupArtifactSummary, DataBackupArtifactError> {
        validate_destination(destination)?;
        let staged_path = staged_path(destination)?;
        let result = self.write_staged_data_backup_artifact(request, &staged_path);
        let summary = match result {
            Ok(summary) => summary,
            Err(error) => {
                cleanup_staged_artifact(&staged_path, Some(&error))?;
                return Err(error);
            }
        };
        if let Err(error) = publish_staged_artifact(&staged_path, destination) {
            cleanup_staged_artifact(&staged_path, Some(&error))?;
            return Err(error);
        }
        Ok(summary)
    }

    fn write_staged_data_backup_artifact(
        &self,
        request: DataBackupArtifactWriteRequest,
        staged_path: &Path,
    ) -> Result<DataBackupArtifactSummary, DataBackupArtifactError> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(staged_path)
            .map_err(|error| {
                DataBackupArtifactError::io(crate::IoFailureSite::BackupLocalFileCreate, error)
            })?;
        let summary = self.write_data_backup_artifact(request, &mut file)?;
        file.sync_all().map_err(|error| {
            DataBackupArtifactError::io(crate::IoFailureSite::BackupLocalFileSync, error)
        })?;
        file.seek(SeekFrom::Start(0)).map_err(|error| {
            DataBackupArtifactError::io(crate::IoFailureSite::BackupLocalFileRewind, error)
        })?;
        self.validate_data_backup_artifact(&mut file)?;
        Ok(summary)
    }

    pub(crate) fn verify_local_backup_recovery_phrase<W>(
        &self,
        recovery_phrase_words: &[(usize, W)],
    ) -> Result<(), DataBackupArtifactError>
    where
        W: AsRef<str>,
    {
        let words = self
            .host
            .backup_normalized_restore_phrase(recovery_phrase_words)
            .map_err(|failure| {
                self.diagnostics.record_runtime_local_failure(
                    "recovery-phrase-backup-verification",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        failure.diagnostic_class(),
                    ),
                    false,
                );
                DataBackupArtifactError::RecoveryPhraseIncomplete
            })?;
        let record = self
            .host
            .require_recovery_phrase_record()
            .map_err(|error| DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-recovery-phrase-record-read",
                reason: error
                    .reason
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::RUNTIME_COMMAND_UNAVAILABLE)
                    .as_str(),
            })?;
        if record.recovery_phrase_confirmed_at_unix_ms.is_none() {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-recovery-phrase-record-validate",
                reason: "recovery-phrase-unconfirmed",
            });
        }
        self.host
            .backup_verify_recovery_phrase_with_committed_wrap(self.vault_bootstrap_store, words)
            .map_err(|failure| match *failure.code() {
                crate::SecurityFailureCode::RecoveryPhraseMismatch => {
                    DataBackupArtifactError::RecoveryPhraseMismatch
                }
                _ => DataBackupArtifactError::AuthorityUnavailable {
                    operation: "backup-recovery-phrase-verify",
                    reason: failure.reason(),
                },
            })?;
        Ok(())
    }
}

fn validate_destination(destination: &Path) -> Result<(), DataBackupArtifactError> {
    if destination
        .file_name()
        .and_then(|value| value.to_str())
        .is_none_or(|value| value.trim().is_empty())
        || !destination
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("facetsbackup"))
        || destination.parent().is_none()
        || destination.is_dir()
    {
        return Err(DataBackupArtifactError::InvalidDestination);
    }
    Ok(())
}

fn staged_path(destination: &Path) -> Result<PathBuf, DataBackupArtifactError> {
    let parent = destination
        .parent()
        .ok_or(DataBackupArtifactError::InvalidDestination)?;
    let name = destination
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or(DataBackupArtifactError::InvalidDestination)?;
    Ok(parent.join(format!(".{name}.{}.partial", uuid::Uuid::new_v4().simple())))
}

fn publish_staged_artifact(
    staged_path: &Path,
    destination: &Path,
) -> Result<(), DataBackupArtifactError> {
    std::fs::rename(staged_path, destination).map_err(|error| {
        DataBackupArtifactError::io(crate::IoFailureSite::BackupLocalFilePublish, error)
    })?;
    let parent = destination
        .parent()
        .ok_or(DataBackupArtifactError::InvalidDestination)?;
    crate::platform::sync_directory(parent).map_err(|error| {
        DataBackupArtifactError::io(crate::IoFailureSite::BackupLocalDirectorySync, error)
    })
}

fn cleanup_staged_artifact(
    staged_path: &Path,
    primary: Option<&DataBackupArtifactError>,
) -> Result<(), DataBackupArtifactError> {
    match std::fs::remove_file(staged_path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(DataBackupArtifactError::CleanupFailed {
            diagnostic: crate::IoFailureSite::BackupLocalStagingCleanup.class(error.kind()),
            primary: primary.cloned().map(Box::new),
        }),
    }
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn backup_verify_local_backup_recovery_phrase_for_test<W>(
        &self,
        recovery_phrase_words: &[(usize, W)],
    ) -> Result<(), DataBackupArtifactError>
    where
        W: AsRef<str>,
    {
        self.verify_local_backup_recovery_phrase(recovery_phrase_words)
    }
}
