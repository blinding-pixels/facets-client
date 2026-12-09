use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use crate::DataBackupFailureReason;
use crate::{BackupObjectBrokerPort, ObjectEdgeByteSource};
use crate::{DataBackupArtifactError, DataBackupArtifactWriteRequest, FilesRuntimeError};
use facets_runtime_foundation::cloud_session::authority::RuntimeCloudSessionFenceVerifier;
use facets_sync::relay::transport::{
    object_broker::{FileRevisionUploadPart, FileRevisionUploadState, FileRevisionUploadTransport},
    vault_backups::*,
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::Arc,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupCloudCompletion {
    pub backup_generation: u64,
    pub artifact_size_bytes: u64,
    pub artifact_created_at_unix_ms: u64,
    pub completed_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBackupCloudFailureStage {
    CloudAuthority,
    LatestManifest,
    ArtifactStaging,
    ArtifactWrite,
    ArtifactValidation,
    ArtifactDigest,
    UploadBegin,
    UploadStatus,
    UploadExtend,
    UploadGrant,
    ProviderUpload,
    UploadComplete,
    ProviderDownload,
    Restore,
    SessionFence,
}

impl DataBackupCloudFailureStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CloudAuthority => "cloud-authority",
            Self::LatestManifest => "latest-manifest",
            Self::ArtifactStaging => "artifact-staging",
            Self::ArtifactWrite => "artifact-write",
            Self::ArtifactValidation => "artifact-validation",
            Self::ArtifactDigest => "artifact-digest",
            Self::UploadBegin => "upload-begin",
            Self::UploadStatus => "upload-status",
            Self::UploadExtend => "upload-extend",
            Self::UploadGrant => "upload-grant",
            Self::ProviderUpload => "provider-upload",
            Self::UploadComplete => "upload-complete",
            Self::ProviderDownload => "provider-download",
            Self::Restore => "restore",
            Self::SessionFence => "session-fence",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupCloudError {
    stage: DataBackupCloudFailureStage,
    reason: String,
    public_reason: DataBackupFailureReason,
}

impl DataBackupCloudError {
    pub fn stage(&self) -> DataBackupCloudFailureStage {
        self.stage
    }

    pub fn public_reason(&self) -> DataBackupFailureReason {
        self.public_reason
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    fn new(stage: DataBackupCloudFailureStage, reason: impl Into<String>) -> Self {
        Self {
            stage,
            reason: reason.into(),
            public_reason: DataBackupFailureReason::Unavailable,
        }
    }

    fn with_public_reason(mut self, reason: DataBackupFailureReason) -> Self {
        self.public_reason = reason;
        self
    }

    fn artifact(stage: DataBackupCloudFailureStage, error: DataBackupArtifactError) -> Self {
        Self::new(stage, error.diagnostic_reason()).with_public_reason(
            match error.public_reason() {
                DataBackupFailureReason::ChooseAnotherFile
                | DataBackupFailureReason::ChooseSaveLocation => {
                    DataBackupFailureReason::Unavailable
                }
                reason => reason,
            },
        )
    }

    fn transport(stage: DataBackupCloudFailureStage, error: &FilesRuntimeError) -> Self {
        Self::new(stage, error.diagnostic_reason())
            .with_public_reason(DataBackupFailureReason::from_files_error(error))
    }

    fn invalid(stage: DataBackupCloudFailureStage) -> Self {
        Self::new(stage, "backup-cloud-response-invalid")
    }

    fn io(
        stage: DataBackupCloudFailureStage,
        site: crate::IoFailureSite,
        error: std::io::Error,
    ) -> Self {
        Self::new(stage, site.class(error.kind()).as_str()).with_public_reason(
            match DataBackupFailureReason::from_io_kind(error.kind()) {
                DataBackupFailureReason::ChooseSaveLocation => DataBackupFailureReason::Unavailable,
                reason => reason,
            },
        )
    }

    fn cleanup(
        stage: DataBackupCloudFailureStage,
        error: crate::backup_staging::BackupStagingCleanupError,
        primary: Option<&Self>,
    ) -> Self {
        let cleanup_reason = error.diagnostic_reason();
        match primary {
            Some(primary) => Self::new(
                stage,
                format!(
                    "{cleanup_reason}.after-{}.{}",
                    primary.stage.as_str(),
                    primary.reason
                ),
            ),
            None => Self::new(stage, cleanup_reason),
        }
    }
}

fn artifact_error_refuses_generation(error: &DataBackupArtifactError) -> bool {
    match error {
        DataBackupArtifactError::InvalidArtifact
        | DataBackupArtifactError::ForeignAccountArtifact
        | DataBackupArtifactError::UnsupportedArtifactVersion
        | DataBackupArtifactError::Crypto(_)
        | DataBackupArtifactError::SemanticImage(_)
        | DataBackupArtifactError::Json { .. }
        | DataBackupArtifactError::NumericRange(_) => true,
        DataBackupArtifactError::ReadFailed(kind) => *kind == std::io::ErrorKind::UnexpectedEof,
        DataBackupArtifactError::AccountBindingUnavailable
        | DataBackupArtifactError::VaultManifestUnavailable
        | DataBackupArtifactError::LocalRootUnavailable
        | DataBackupArtifactError::DeviceCertificateUnavailable
        | DataBackupArtifactError::SourceFileUnavailable(_)
        | DataBackupArtifactError::SourceFileChanged
        | DataBackupArtifactError::AuthorityUnavailable { .. }
        | DataBackupArtifactError::Io { .. }
        | DataBackupArtifactError::CleanupFailed { .. }
        | DataBackupArtifactError::InvalidDestination
        | DataBackupArtifactError::LocalFileCreateFailed
        | DataBackupArtifactError::LocalFileSyncFailed
        | DataBackupArtifactError::RecoveryPhraseUnavailable
        | DataBackupArtifactError::RecoveryPhraseIncomplete
        | DataBackupArtifactError::RecoveryPhraseMismatch
        | DataBackupArtifactError::WriteFailed(_) => false,
    }
}

fn download_error_refuses_generation(error: &FilesRuntimeError) -> bool {
    matches!(
        error,
        FilesRuntimeError::RemoteMaterializationUnavailable {
            stage: crate::RemoteFileMaterializationStage::CiphertextIntegrity,
            ..
        }
    )
}

enum CloudRestoreCandidate {
    Restored(crate::DataBackupRestoreSummary),
    Refused(DataBackupCloudError),
}

enum CloudArtifactIdentity {
    Genuine,
    Refused(DataBackupCloudError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupCloudRefusedGeneration {
    pub backup_generation: u64,
    pub stage: DataBackupCloudFailureStage,
    pub reason: DataBackupFailureReason,
    pub diagnostic_reason: String,
}

impl DataBackupCloudRefusedGeneration {
    fn from_error(backup_generation: u64, error: &DataBackupCloudError) -> Self {
        Self {
            backup_generation,
            stage: error.stage(),
            reason: DataBackupFailureReason::BackupUnavailable,
            diagnostic_reason: error.reason().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupCloudRestore {
    pub restored: DataBackupCloudCompletion,
    pub summary: crate::DataBackupRestoreSummary,
    pub refused: Vec<DataBackupCloudRefusedGeneration>,
}

impl std::fmt::Display for DataBackupCloudError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.stage.as_str(), self.reason)
    }
}

impl std::error::Error for DataBackupCloudError {}

struct StagedCloudArtifact {
    directory: PathBuf,
    path: PathBuf,
    file: File,
}

impl StagedCloudArtifact {
    fn create(session_suffix: fn() -> String) -> Result<Self, DataBackupCloudError> {
        let directory =
            std::env::temp_dir().join(format!("facets-data-backup-{}", session_suffix()));
        crate::platform::create_private_directory(&directory).map_err(|error| {
            DataBackupCloudError::io(
                DataBackupCloudFailureStage::ArtifactStaging,
                crate::IoFailureSite::BackupCloudStagingDirectoryCreate,
                error,
            )
        })?;
        let path = directory.join("artifact.facetsbackup.partial");
        let file = match crate::platform::create_private_file(&path) {
            Ok(file) => file,
            Err(error) => {
                let primary = DataBackupCloudError::io(
                    DataBackupCloudFailureStage::ArtifactStaging,
                    crate::IoFailureSite::BackupCloudStagingFileCreate,
                    error,
                );
                if let Err(cleanup_error) =
                    crate::backup_staging::cleanup_private_artifact(&path, &directory)
                {
                    return Err(DataBackupCloudError::cleanup(
                        DataBackupCloudFailureStage::ArtifactStaging,
                        cleanup_error,
                        Some(&primary),
                    ));
                }
                return Err(primary);
            }
        };
        Ok(Self {
            directory,
            path,
            file,
        })
    }

    fn cleanup(self, primary: Option<&DataBackupCloudError>) -> Result<(), DataBackupCloudError> {
        let Self {
            directory,
            path,
            file,
        } = self;
        drop(file);
        crate::backup_staging::cleanup_private_artifact(&path, &directory).map_err(|error| {
            DataBackupCloudError::cleanup(
                DataBackupCloudFailureStage::ArtifactStaging,
                error,
                primary,
            )
        })
    }
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub fn query_cloud_data_backup(
        &self,
    ) -> Result<Option<DataBackupCloudCompletion>, DataBackupCloudError> {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| {
                DataBackupCloudError::new(
                    DataBackupCloudFailureStage::CloudAuthority,
                    error.reason(),
                )
                .with_public_reason(DataBackupFailureReason::from_cloud_config_error(&error))
            })?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        let client = self
            .host
            .backup_object_broker_client(configured.relay_config)
            .map_err(|error| {
                DataBackupCloudError::transport(DataBackupCloudFailureStage::CloudAuthority, &error)
            })?;
        let available = client.available_data_backups(None).map_err(|error| {
            DataBackupCloudError::transport(DataBackupCloudFailureStage::LatestManifest, &error)
        })?;
        ensure_current(&verifier)?;
        available.newest().map(completion_from_manifest).transpose()
    }

    pub fn create_cloud_data_backup(
        &self,
        created_at_unix_ms: u64,
    ) -> Result<DataBackupCloudCompletion, DataBackupCloudError> {
        if created_at_unix_ms == 0 {
            return Err(DataBackupCloudError::new(
                DataBackupCloudFailureStage::ArtifactWrite,
                "backup-cloud-clock-unavailable",
            ));
        }
        self.refuse_cloud_backup_while_account_deletion_requested()?;
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| {
                DataBackupCloudError::new(
                    DataBackupCloudFailureStage::CloudAuthority,
                    error.reason(),
                )
                .with_public_reason(DataBackupFailureReason::from_cloud_config_error(&error))
            })?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        let client = self
            .host
            .backup_object_broker_client(configured.relay_config)
            .map_err(|error| {
                DataBackupCloudError::transport(DataBackupCloudFailureStage::CloudAuthority, &error)
            })?;
        let available = client.available_data_backups(None).map_err(|error| {
            DataBackupCloudError::transport(DataBackupCloudFailureStage::LatestManifest, &error)
        })?;
        ensure_current(&verifier)?;
        let (backup_generation, envelope_predecessor, relay_predecessor) =
            next_backup_coordinates(available.newest())?;
        let backup_id = uuid::Uuid::new_v4().to_string();
        let client_mutation_id = uuid::Uuid::new_v4().to_string();
        let mut staged = StagedCloudArtifact::create(H::backup_unique_session_suffix)?;
        let result = (|| {
            let summary = self
                .write_data_backup_artifact(
                    DataBackupArtifactWriteRequest {
                        backup_id: backup_id.clone(),
                        backup_generation,
                        created_at_unix_ms,
                        predecessor: envelope_predecessor,
                    },
                    &mut staged.file,
                )
                .map_err(|error| {
                    DataBackupCloudError::artifact(
                        DataBackupCloudFailureStage::ArtifactWrite,
                        error,
                    )
                })?;
            staged.file.sync_all().map_err(|error| {
                DataBackupCloudError::io(
                    DataBackupCloudFailureStage::ArtifactStaging,
                    crate::IoFailureSite::BackupCloudStagingSync,
                    error,
                )
            })?;
            staged.file.seek(SeekFrom::Start(0)).map_err(|error| {
                DataBackupCloudError::io(
                    DataBackupCloudFailureStage::ArtifactValidation,
                    crate::IoFailureSite::BackupCloudStagingRewind,
                    error,
                )
            })?;
            self.validate_data_backup_artifact(&mut staged.file)
                .map_err(|error| {
                    DataBackupCloudError::artifact(
                        DataBackupCloudFailureStage::ArtifactValidation,
                        error,
                    )
                })?;
            let artifact_sha256 = digest_staged_artifact(&mut staged.file)?;
            let artifact_size_bytes = staged
                .file
                .metadata()
                .map_err(|error| {
                    DataBackupCloudError::io(
                        DataBackupCloudFailureStage::ArtifactDigest,
                        crate::IoFailureSite::BackupCloudStagingMetadata,
                        error,
                    )
                })?
                .len();
            if artifact_size_bytes == 0 || artifact_size_bytes != summary.artifact_size_bytes {
                return Err(DataBackupCloudError::invalid(
                    DataBackupCloudFailureStage::ArtifactDigest,
                ));
            }
            let begun = client
                .begin_data_backup_upload(BeginDataBackupUploadRequest {
                    client_mutation_id: client_mutation_id.clone(),
                    backup_id: backup_id.clone(),
                    backup_generation,
                    predecessor: relay_predecessor,
                    artifact_size_bytes,
                    artifact_sha256: artifact_sha256.clone(),
                    artifact_created_at_unix_ms: created_at_unix_ms,
                })
                .map_err(|error| {
                    DataBackupCloudError::transport(
                        DataBackupCloudFailureStage::UploadBegin,
                        &error,
                    )
                })?;
            ensure_current(&verifier)?;
            validate_upload_plan(
                &begun.backup_id,
                begun.backup_generation,
                &backup_id,
                backup_generation,
                begun.transport,
                &begun.parts,
                artifact_size_bytes,
            )?;
            let status = client
                .data_backup_upload_status(DataBackupUploadStatusRequest {
                    upload_session_id: begun.upload_session_id.clone(),
                })
                .map_err(|error| {
                    DataBackupCloudError::transport(
                        DataBackupCloudFailureStage::UploadStatus,
                        &error,
                    )
                })?;
            ensure_current(&verifier)?;
            validate_upload_status(
                &status.backup_id,
                &status.upload_session_id,
                status.state,
                &status.missing_parts,
                &backup_id,
                &begun.upload_session_id,
                &begun.parts,
            )?;
            let source_file = staged.file.try_clone().map_err(|error| {
                DataBackupCloudError::io(
                    DataBackupCloudFailureStage::ArtifactStaging,
                    crate::IoFailureSite::BackupCloudStagingClone,
                    error,
                )
            })?;
            let source: Arc<dyn ObjectEdgeByteSource> =
                H::backup_ciphertext_source(source_file, artifact_size_bytes);
            for part in &status.missing_parts {
                keep_data_backup_upload_session_alive(
                    &client,
                    &begun.upload_session_id,
                    &verifier,
                )?;
                let grant = client
                    .issue_data_backup_upload_grant(IssueDataBackupUploadGrantRequest {
                        upload_session_id: begun.upload_session_id.clone(),
                        part_number: part.part_number,
                    })
                    .map_err(|error| {
                        DataBackupCloudError::transport(
                            DataBackupCloudFailureStage::UploadGrant,
                            &error,
                        )
                    })?;
                ensure_current(&verifier)?;
                client
                    .upload_data_backup_part(
                        &backup_id,
                        &begun.upload_session_id,
                        part,
                        &grant,
                        Arc::clone(&source),
                    )
                    .map_err(|error| {
                        DataBackupCloudError::transport(
                            DataBackupCloudFailureStage::ProviderUpload,
                            &error,
                        )
                    })?;
                ensure_current(&verifier)?;
            }
            keep_data_backup_upload_session_alive(&client, &begun.upload_session_id, &verifier)?;
            let completed = client
                .complete_data_backup_upload(CompleteDataBackupUploadRequest {
                    client_mutation_id,
                    upload_session_id: begun.upload_session_id,
                })
                .map_err(|error| {
                    DataBackupCloudError::transport(
                        DataBackupCloudFailureStage::UploadComplete,
                        &error,
                    )
                })?;
            ensure_current(&verifier)?;
            validate_completion(
                &completed,
                &backup_id,
                backup_generation,
                artifact_size_bytes,
                &artifact_sha256,
                created_at_unix_ms,
            )?;
            Ok(DataBackupCloudCompletion {
                backup_generation,
                artifact_size_bytes,
                artifact_created_at_unix_ms: created_at_unix_ms,
                completed_at_unix_ms: completed.completed_at_unix_ms,
            })
        })();
        let cleanup = staged.cleanup(result.as_ref().err());
        match (result, cleanup) {
            (Ok(completion), Ok(())) => {
                self.record_cloud_backup_observation(
                    Some(&completion),
                    facets_clock_entropy::positive_unix_time_ms().unwrap_or(created_at_unix_ms),
                );
                Ok(completion)
            }
            (Err(error), Ok(())) => Err(error),
            (_, Err(error)) => Err(error),
        }
    }

    fn refuse_cloud_backup_while_account_deletion_requested(
        &self,
    ) -> Result<(), DataBackupCloudError> {
        let unavailable = || {
            DataBackupCloudError::new(
                DataBackupCloudFailureStage::CloudAuthority,
                "backup-cloud-account-authority-unavailable",
            )
            .with_public_reason(DataBackupFailureReason::AccountUnavailable)
        };
        let account_id = match self.authority.lock_account_binding() {
            Ok(binding) => binding.as_ref().map(|binding| binding.account_id.clone()),
            Err(poisoned) => poisoned
                .into_inner()
                .as_ref()
                .map(|binding| binding.account_id.clone()),
        }
        .ok_or_else(unavailable)?;
        let store_unavailable = |error: crate::RuntimeStoreAccessError| {
            DataBackupCloudError::new(DataBackupCloudFailureStage::CloudAuthority, error.reason())
                .with_public_reason(
                    DataBackupFailureReason::data_backup_failure_from_store_error(&error),
                )
        };
        let requested = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| store_unavailable(error.into()))?
            .load_account_deletion_request(&account_id)
            .inspect_err(|error| {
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
            })
            .map_err(|error| store_unavailable(error.into()))?
            .is_some();
        if requested {
            return Err(DataBackupCloudError::new(
                DataBackupCloudFailureStage::CloudAuthority,
                "backup-cloud-account-deletion-requested",
            )
            .with_public_reason(DataBackupFailureReason::AccountUnavailable));
        }
        Ok(())
    }

    pub fn restore_cloud_data_backup(
        &self,
        confirmed_backup_generation: Option<u64>,
    ) -> Result<DataBackupCloudRestore, DataBackupCloudError> {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| {
                DataBackupCloudError::new(
                    DataBackupCloudFailureStage::CloudAuthority,
                    error.reason(),
                )
                .with_public_reason(DataBackupFailureReason::from_cloud_config_error(&error))
            })?;
        let verifier = self
            .host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence);
        let client = self
            .host
            .backup_object_broker_client(configured.relay_config)
            .map_err(|error| {
                DataBackupCloudError::transport(DataBackupCloudFailureStage::CloudAuthority, &error)
            })?;
        let mut refused = Vec::new();
        let mut below_generation = confirmed_backup_generation
            .map(|generation| generation.checked_add(1).unwrap_or(generation));
        let mut offered_any = false;
        loop {
            let page = client
                .available_data_backups(below_generation)
                .map_err(|error| {
                    DataBackupCloudError::transport(
                        DataBackupCloudFailureStage::LatestManifest,
                        &error,
                    )
                })?;
            ensure_current(&verifier)?;
            let mut candidates = page.generations;
            candidates.sort_by(|left, right| right.backup_generation.cmp(&left.backup_generation));
            candidates.retain(|manifest| {
                below_generation.is_none_or(|bound| manifest.backup_generation < bound)
            });
            if candidates.is_empty() {
                break;
            }
            offered_any = true;
            let lowest_offered = candidates
                .last()
                .map(|manifest| manifest.backup_generation)
                .unwrap_or_default();
            for manifest in candidates {
                let completion = match completion_from_manifest(&manifest) {
                    Ok(completion) => completion,
                    Err(error) => {
                        refused.push(DataBackupCloudRefusedGeneration::from_error(
                            manifest.backup_generation,
                            &error,
                        ));
                        continue;
                    }
                };
                match self.restore_one_cloud_data_backup(&client, &verifier, &manifest)? {
                    CloudRestoreCandidate::Restored(summary) => {
                        return Ok(DataBackupCloudRestore {
                            restored: completion,
                            summary,
                            refused,
                        })
                    }
                    CloudRestoreCandidate::Refused(error) => {
                        refused.push(DataBackupCloudRefusedGeneration::from_error(
                            manifest.backup_generation,
                            &error,
                        ));
                    }
                }
            }
            below_generation = Some(lowest_offered);
            if lowest_offered <= 1 {
                break;
            }
        }
        if !offered_any && refused.is_empty() {
            return Err(DataBackupCloudError::new(
                DataBackupCloudFailureStage::LatestManifest,
                "backup-cloud-backup-unavailable",
            )
            .with_public_reason(DataBackupFailureReason::BackupUnavailable));
        }
        Err(DataBackupCloudError::new(
            DataBackupCloudFailureStage::ArtifactValidation,
            "backup-cloud-no-genuine-generation",
        )
        .with_public_reason(DataBackupFailureReason::BackupUnavailable))
    }

    fn restore_one_cloud_data_backup(
        &self,
        client: &H::BackupObjectBrokerClient,
        verifier: &RuntimeCloudSessionFenceVerifier<'_>,
        manifest: &DataBackupManifest,
    ) -> Result<CloudRestoreCandidate, DataBackupCloudError> {
        let mut staged = StagedCloudArtifact::create(H::backup_unique_session_suffix)?;
        let result = (|| {
            if let Err(error) = client.download_data_backup_to_writer(manifest, &mut staged.file) {
                let cloud = DataBackupCloudError::transport(
                    DataBackupCloudFailureStage::ProviderDownload,
                    &error,
                );
                return if download_error_refuses_generation(&error) {
                    Ok(CloudRestoreCandidate::Refused(cloud))
                } else {
                    Err(cloud)
                };
            }
            staged.file.sync_all().map_err(|error| {
                DataBackupCloudError::io(
                    DataBackupCloudFailureStage::ProviderDownload,
                    crate::IoFailureSite::BackupCloudDownloadSync,
                    error,
                )
            })?;
            let downloaded_size = staged
                .file
                .metadata()
                .map_err(|error| {
                    DataBackupCloudError::io(
                        DataBackupCloudFailureStage::ProviderDownload,
                        crate::IoFailureSite::BackupCloudDownloadMetadata,
                        error,
                    )
                })?
                .len();
            if downloaded_size != manifest.artifact_size_bytes {
                return Ok(CloudRestoreCandidate::Refused(DataBackupCloudError::new(
                    DataBackupCloudFailureStage::ArtifactValidation,
                    "backup-cloud-download-size-mismatch",
                )));
            }
            ensure_current(verifier)?;
            match self.validate_staged_cloud_artifact(&staged.path, manifest)? {
                CloudArtifactIdentity::Refused(error) => {
                    return Ok(CloudRestoreCandidate::Refused(error))
                }
                CloudArtifactIdentity::Genuine => {}
            }
            self.restore_data_backup_artifact_from_path(&staged.path)
                .map(CloudRestoreCandidate::Restored)
                .map_err(|error| {
                    DataBackupCloudError::new(
                        DataBackupCloudFailureStage::Restore,
                        format!("{}.{}", error.stage().as_str(), error.reason()),
                    )
                    .with_public_reason(error.public_reason())
                })
        })();
        let cleanup = staged.cleanup(result.as_ref().err());
        match (result, cleanup) {
            (Ok(candidate), Ok(())) => Ok(candidate),
            (Err(error), Ok(())) => Err(error),
            (_, Err(error)) => Err(error),
        }
    }

    fn validate_staged_cloud_artifact(
        &self,
        path: &std::path::Path,
        manifest: &DataBackupManifest,
    ) -> Result<CloudArtifactIdentity, DataBackupCloudError> {
        let mut file = File::open(path).map_err(|error| {
            DataBackupCloudError::io(
                DataBackupCloudFailureStage::ArtifactValidation,
                crate::IoFailureSite::BackupCloudValidateOpen,
                error,
            )
        })?;
        let read = match self.read_data_backup_artifact_with_metadata(&mut file, &mut |_| Ok(())) {
            Ok(read) => read,
            Err(error) => {
                let cloud = DataBackupCloudError::artifact(
                    DataBackupCloudFailureStage::ArtifactValidation,
                    error.clone(),
                );
                return if artifact_error_refuses_generation(&error) {
                    Ok(CloudArtifactIdentity::Refused(cloud))
                } else {
                    Err(cloud)
                };
            }
        };
        if read.backup_id != manifest.backup_id
            || read.backup_generation != manifest.backup_generation
            || read.created_at_unix_ms != manifest.artifact_created_at_unix_ms
        {
            return Ok(CloudArtifactIdentity::Refused(DataBackupCloudError::new(
                DataBackupCloudFailureStage::ArtifactValidation,
                "backup-cloud-manifest-artifact-identity-mismatch",
            )));
        }
        if let Err(error) =
            crate::backup_restore::preflight_restored_image(self.diagnostics, &read.image)
        {
            return Ok(CloudArtifactIdentity::Refused(DataBackupCloudError::new(
                DataBackupCloudFailureStage::ArtifactValidation,
                format!("{}.{}", error.stage().as_str(), error.reason()),
            )));
        }
        Ok(CloudArtifactIdentity::Genuine)
    }
}

pub(crate) fn completion_from_manifest(
    manifest: &DataBackupManifest,
) -> Result<DataBackupCloudCompletion, DataBackupCloudError> {
    if manifest.backup_id.is_empty()
        || manifest.backup_generation == 0
        || manifest.artifact_size_bytes == 0
        || facets_crypto::Sha256Hex::parse(&manifest.artifact_sha256).is_err()
        || manifest.artifact_created_at_unix_ms == 0
        || manifest.completed_at_unix_ms == 0
    {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::LatestManifest,
        ));
    }
    Ok(DataBackupCloudCompletion {
        backup_generation: manifest.backup_generation,
        artifact_size_bytes: manifest.artifact_size_bytes,
        artifact_created_at_unix_ms: manifest.artifact_created_at_unix_ms,
        completed_at_unix_ms: manifest.completed_at_unix_ms,
    })
}

fn next_backup_coordinates(
    latest: Option<&DataBackupManifest>,
) -> Result<
    (
        u64,
        facets_crypto::VaultBackupPredecessor,
        DataBackupPredecessor,
    ),
    DataBackupCloudError,
> {
    match latest {
        None => Ok((
            1,
            facets_crypto::VaultBackupPredecessor::genesis(),
            DataBackupPredecessor {
                backup_id: None,
                backup_generation: 0,
                artifact_sha256: None,
            },
        )),
        Some(latest) => {
            let generation = latest.backup_generation.checked_add(1).ok_or_else(|| {
                DataBackupCloudError::invalid(DataBackupCloudFailureStage::LatestManifest)
            })?;
            let envelope = facets_crypto::VaultBackupPredecessor {
                backup_id: Some(latest.backup_id.clone()),
                backup_generation: latest.backup_generation,
                ciphertext_sha256: Some(latest.artifact_sha256.clone()),
            };
            envelope.validate().map_err(|error| {
                DataBackupCloudError::new(
                    DataBackupCloudFailureStage::LatestManifest,
                    error.diagnostic_reason(),
                )
            })?;
            Ok((
                generation,
                envelope,
                DataBackupPredecessor {
                    backup_id: Some(latest.backup_id.clone()),
                    backup_generation: latest.backup_generation,
                    artifact_sha256: Some(latest.artifact_sha256.clone()),
                },
            ))
        }
    }
}

fn validate_upload_plan(
    response_backup_id: &str,
    response_generation: u64,
    expected_backup_id: &str,
    expected_generation: u64,
    transport: FileRevisionUploadTransport,
    parts: &[FileRevisionUploadPart],
    artifact_size_bytes: u64,
) -> Result<(), DataBackupCloudError> {
    if response_backup_id != expected_backup_id
        || response_generation != expected_generation
        || parts.is_empty()
        || (transport == FileRevisionUploadTransport::SingleObject && parts.len() != 1)
    {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::UploadBegin,
        ));
    }
    let mut next_offset = 0_u64;
    for (index, part) in parts.iter().enumerate() {
        let expected_part_number = u16::try_from(index + 1).map_err(|source_error| {
            let _source_error = source_error;
            DataBackupCloudError::new(
                DataBackupCloudFailureStage::UploadBegin,
                "backup-cloud-upload-part-number.numeric-range",
            )
        })?;
        if part.part_number != expected_part_number
            || part.ciphertext_offset_bytes != next_offset
            || part.stored_size_bytes == 0
        {
            return Err(DataBackupCloudError::invalid(
                DataBackupCloudFailureStage::UploadBegin,
            ));
        }
        next_offset = next_offset
            .checked_add(part.stored_size_bytes)
            .ok_or_else(|| {
                DataBackupCloudError::invalid(DataBackupCloudFailureStage::UploadBegin)
            })?;
    }
    if next_offset != artifact_size_bytes {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::UploadBegin,
        ));
    }
    Ok(())
}

fn validate_upload_status(
    response_backup_id: &str,
    response_session_id: &str,
    state: FileRevisionUploadState,
    missing_parts: &[FileRevisionUploadPart],
    expected_backup_id: &str,
    expected_session_id: &str,
    planned_parts: &[FileRevisionUploadPart],
) -> Result<(), DataBackupCloudError> {
    if response_backup_id != expected_backup_id
        || response_session_id != expected_session_id
        || !matches!(
            state,
            FileRevisionUploadState::Pending
                | FileRevisionUploadState::Uploading
                | FileRevisionUploadState::ReadyToComplete
                | FileRevisionUploadState::Available
        )
        || missing_parts
            .iter()
            .any(|part| !planned_parts.contains(part))
        || missing_parts.windows(2).any(|pair| match pair {
            [left, right] => {
                left.part_number >= right.part_number
                    || left
                        .ciphertext_offset_bytes
                        .saturating_add(left.stored_size_bytes)
                        > right.ciphertext_offset_bytes
            }
            _ => true,
        })
        || (matches!(
            state,
            FileRevisionUploadState::ReadyToComplete | FileRevisionUploadState::Available
        ) && !missing_parts.is_empty())
    {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::UploadStatus,
        ));
    }
    Ok(())
}

fn validate_completion(
    completed: &DataBackupManifest,
    expected_backup_id: &str,
    expected_generation: u64,
    expected_size_bytes: u64,
    expected_sha256: &str,
    expected_created_at_unix_ms: u64,
) -> Result<(), DataBackupCloudError> {
    if completed.backup_id != expected_backup_id
        || completed.backup_generation != expected_generation
        || completed.artifact_size_bytes != expected_size_bytes
        || completed.artifact_sha256 != expected_sha256
        || completed.artifact_created_at_unix_ms != expected_created_at_unix_ms
        || completed.completed_at_unix_ms == 0
    {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::UploadComplete,
        ));
    }
    completion_from_manifest(completed).map_err(|error| {
        DataBackupCloudError::new(
            DataBackupCloudFailureStage::UploadComplete,
            format!(
                "completion-validation.{}.{}",
                error.stage().as_str(),
                error.reason()
            ),
        )
    })?;
    Ok(())
}

fn keep_data_backup_upload_session_alive(
    client: &impl BackupObjectBrokerPort,
    upload_session_id: &str,
    verifier: &RuntimeCloudSessionFenceVerifier<'_>,
) -> Result<(), DataBackupCloudError> {
    let extension = client
        .extend_data_backup_upload_session(ExtendDataBackupUploadRequest {
            upload_session_id: upload_session_id.to_string(),
        })
        .map_err(|error| {
            DataBackupCloudError::transport(DataBackupCloudFailureStage::UploadExtend, &error)
        })?;
    ensure_current(verifier)?;
    if extension.upload_session_id != upload_session_id {
        return Err(DataBackupCloudError::invalid(
            DataBackupCloudFailureStage::UploadExtend,
        ));
    }
    Ok(())
}

fn ensure_current(
    verifier: &RuntimeCloudSessionFenceVerifier<'_>,
) -> Result<(), DataBackupCloudError> {
    verifier.ensure_current().map_err(|error| {
        DataBackupCloudError::new(
            DataBackupCloudFailureStage::SessionFence,
            error.diagnostic_reason(),
        )
        .with_public_reason(DataBackupFailureReason::from_authority_reason(
            error.reason(),
        ))
    })
}

fn digest_staged_artifact(file: &mut File) -> Result<String, DataBackupCloudError> {
    file.seek(SeekFrom::Start(0)).map_err(|error| {
        DataBackupCloudError::io(
            DataBackupCloudFailureStage::ArtifactDigest,
            crate::IoFailureSite::BackupCloudDigestRewind,
            error,
        )
    })?;
    let mut hasher = facets_crypto::FileContentHasher::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            DataBackupCloudError::io(
                DataBackupCloudFailureStage::ArtifactDigest,
                crate::IoFailureSite::BackupCloudStagingRead,
                error,
            )
        })?;
        if read == 0 {
            break;
        }
        let bytes = buffer.get(..read).ok_or_else(|| {
            DataBackupCloudError::invalid(DataBackupCloudFailureStage::ArtifactDigest)
        })?;
        hasher.update(bytes);
    }
    Ok(hasher.finalize_hex())
}
