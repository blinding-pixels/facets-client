use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use crate::DataBackupFailureReason;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use facets_store::NewOpaqueUpdate;
use facets_store::{
    operational_project_remap_updates, remap_embedded_file_ids_in_ydoc_update,
    validate_restored_ydoc_history, RestoredYdocError,
};

use crate::{
    CreateProjectRequest, CreateSpaceRequest, DataBackupArtifactError, DataBackupDocument,
    DataBackupFile, DataBackupFileChunk, DataBackupImage, RestoreFileRequest,
    SpaceProjectMutationStatus, DATA_BACKUP_IMAGE_VERSION,
};
use facets_store::space_operational_stream_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBackupRestoreStage {
    ArtifactValidation,
    ArtifactStaging,
    SpaceCreate,
    ProjectCreate,
    OperationalReplay,
    DocumentCreate,
    DocumentReplay,
    FileReplay,
}

impl DataBackupRestoreStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtifactValidation => "artifact-validation",
            Self::ArtifactStaging => "artifact-staging",
            Self::SpaceCreate => "space-create",
            Self::ProjectCreate => "project-create",
            Self::OperationalReplay => "operational-replay",
            Self::DocumentCreate => "document-create",
            Self::DocumentReplay => "document-replay",
            Self::FileReplay => "file-replay",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupRestoreError {
    stage: DataBackupRestoreStage,
    reason: String,
    public_reason: DataBackupFailureReason,
}

impl DataBackupRestoreError {
    pub fn stage(&self) -> DataBackupRestoreStage {
        self.stage
    }

    pub fn public_reason(&self) -> DataBackupFailureReason {
        self.public_reason
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    fn new(stage: DataBackupRestoreStage, reason: impl Into<String>) -> Self {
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

    fn artifact(stage: DataBackupRestoreStage, error: DataBackupArtifactError) -> Self {
        Self::new(stage, error.diagnostic_reason()).with_public_reason(
            match (stage, error.public_reason()) {
                (
                    DataBackupRestoreStage::ArtifactStaging,
                    DataBackupFailureReason::ChooseSaveLocation,
                ) => DataBackupFailureReason::Unavailable,
                (_, reason) => reason,
            },
        )
    }

    fn io(
        stage: DataBackupRestoreStage,
        site: crate::IoFailureSite,
        error: std::io::Error,
    ) -> Self {
        Self::new(stage, site.class(error.kind()).as_str()).with_public_reason(
            if stage == DataBackupRestoreStage::ArtifactValidation {
                DataBackupFailureReason::ChooseAnotherFile
            } else {
                match DataBackupFailureReason::from_io_kind(error.kind()) {
                    DataBackupFailureReason::ChooseSaveLocation => {
                        DataBackupFailureReason::Unavailable
                    }
                    reason => reason,
                }
            },
        )
    }

    fn cleanup(
        error: crate::backup_staging::BackupStagingCleanupError,
        primary: Option<&Self>,
    ) -> Self {
        let cleanup_reason = error.diagnostic_reason();
        match primary {
            Some(primary) => Self::new(
                DataBackupRestoreStage::ArtifactStaging,
                format!(
                    "{cleanup_reason}.after-{}.{}",
                    primary.stage.as_str(),
                    primary.reason
                ),
            ),
            None => Self::new(DataBackupRestoreStage::ArtifactStaging, cleanup_reason),
        }
    }
}

impl std::fmt::Display for DataBackupRestoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.stage.as_str(), self.reason)
    }
}

impl std::error::Error for DataBackupRestoreError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupRestoredSpace {
    pub source_space_id: facets_sync::SpaceId,
    pub restored_space_id: facets_sync::SpaceId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackupRestoreSummary {
    pub spaces: Vec<DataBackupRestoredSpace>,
    pub project_count: u64,
    pub document_count: u64,
    pub file_count: u64,
}

pub(crate) fn record_restored_ydoc_decode_cause(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    error: &RestoredYdocError,
) {
    if let RestoredYdocError::UpdateDecode { cause } = error {
        match cause {
            facets_store::RestoredYdocDecodeCause::Merge(failure) => diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ, facets_runtime_foundation::YdocReadFailureSite::StoreRestoredYdocMerge.class(facets_runtime_foundation::JsonFailureSite::StoreRestoredYdocMergeInvalidJson, *failure), false),
            facets_store::RestoredYdocDecodeCause::ApplyHistory(error) => diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_RESTORED_YDOC_APPLY_HISTORY, { diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false),
            facets_store::RestoredYdocDecodeCause::WriterIdentityHistory(error) => diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_RESTORED_YDOC_WRITER_IDENTITY_HISTORY, { diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false),
        }
    }
}

fn restored_ydoc_error(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    data_reason: &'static str,
    error: RestoredYdocError,
) -> DataBackupRestoreError {
    record_restored_ydoc_decode_cause(diagnostics, &error);
    match error {
        RestoredYdocError::UpdateDecode { .. } => {
            invalid_artifact(format!("{data_reason}.update-decode"))
        }
        RestoredYdocError::UpdateApply => invalid_artifact(format!("{data_reason}.update-apply")),
        RestoredYdocError::OperationalRecordInvalid => invalid_artifact(data_reason),
        RestoredYdocError::RemapUpdateTooLarge => {
            invalid_artifact(format!("{data_reason}.remap-update-too-large"))
        }
    }
}

fn invalid_artifact(reason: impl Into<String>) -> DataBackupRestoreError {
    DataBackupRestoreError::new(DataBackupRestoreStage::ArtifactValidation, reason)
        .with_public_reason(DataBackupFailureReason::ChooseAnotherFile)
}

struct StagedRestoreFile {
    descriptor: DataBackupFile,
    path: PathBuf,
    file: Option<File>,
    written_bytes: u64,
}

struct StagedRestoreFiles {
    directory: PathBuf,
    files: BTreeMap<(facets_sync::SpaceId, String), StagedRestoreFile>,
}

impl StagedRestoreFiles {
    fn create(
        image: &DataBackupImage,
        staging_root: &Path,
        session_suffix: fn() -> String,
    ) -> Result<Self, DataBackupRestoreError> {
        crate::platform::ensure_private_directory(staging_root).map_err(|error| {
            DataBackupRestoreError::io(
                DataBackupRestoreStage::ArtifactStaging,
                crate::IoFailureSite::BackupRestoreStagingRootCreate,
                error,
            )
        })?;
        let directory = staging_root.join(format!("restore-{}", session_suffix()));
        crate::platform::create_private_directory(&directory).map_err(|error| {
            DataBackupRestoreError::io(
                DataBackupRestoreStage::ArtifactStaging,
                crate::IoFailureSite::BackupRestoreStagingDirectoryCreate,
                error,
            )
        })?;
        let mut files = BTreeMap::new();
        for (index, (space_id, descriptor)) in image
            .spaces
            .iter()
            .flat_map(|space| {
                space
                    .files
                    .iter()
                    .cloned()
                    .map(|file| (space.source_space_id.clone(), file))
            })
            .enumerate()
        {
            let path = directory.join(format!("file-{index}.plaintext"));
            let file = match crate::platform::create_private_file(&path) {
                Ok(file) => file,
                Err(error) => {
                    let primary = DataBackupRestoreError::io(
                        DataBackupRestoreStage::ArtifactStaging,
                        crate::IoFailureSite::BackupRestoreStagingFileCreate,
                        error,
                    );
                    let mut paths = files
                        .values()
                        .map(|staged: &StagedRestoreFile| staged.path.clone())
                        .collect::<Vec<_>>();
                    paths.push(path);
                    drop(files);
                    if let Err(cleanup_error) = crate::backup_staging::cleanup_private_artifacts(
                        paths.iter().map(PathBuf::as_path),
                        &directory,
                    ) {
                        return Err(DataBackupRestoreError::cleanup(
                            cleanup_error,
                            Some(&primary),
                        ));
                    }
                    return Err(primary);
                }
            };
            let key = (space_id, descriptor.source_file_id.clone());
            if files
                .insert(
                    key,
                    StagedRestoreFile {
                        descriptor,
                        path,
                        file: Some(file),
                        written_bytes: 0,
                    },
                )
                .is_some()
            {
                return Err(invalid_artifact("backup-restore-file-identity-duplicate"));
            }
        }
        Ok(Self { directory, files })
    }

    fn write_chunk(&mut self, chunk: DataBackupFileChunk) -> Result<(), DataBackupArtifactError> {
        let staged = self
            .files
            .get_mut(&(chunk.source_space_id, chunk.source_file_id))
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        if staged.written_bytes != chunk.offset_bytes
            || staged.descriptor.plaintext_size_bytes != chunk.total_size_bytes
        {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        staged
            .file
            .as_mut()
            .ok_or(DataBackupArtifactError::InvalidArtifact)?
            .write_all(&chunk.bytes)
            .map_err(|error| DataBackupArtifactError::WriteFailed(error.kind()))?;
        staged.written_bytes = staged
            .written_bytes
            .checked_add(chunk.bytes.len() as u64)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        Ok(())
    }

    fn finalize(&mut self) -> Result<(), DataBackupRestoreError> {
        for staged in self.files.values_mut() {
            if staged.written_bytes != staged.descriptor.plaintext_size_bytes {
                return Err(DataBackupRestoreError::new(
                    DataBackupRestoreStage::ArtifactStaging,
                    "backup-restore-staging-size-mismatch",
                ));
            }
            let file = staged.file.take().ok_or_else(|| {
                DataBackupRestoreError::new(
                    DataBackupRestoreStage::ArtifactStaging,
                    "backup-restore-staging-file-unavailable",
                )
            })?;
            file.sync_all().map_err(|error| {
                DataBackupRestoreError::io(
                    DataBackupRestoreStage::ArtifactStaging,
                    crate::IoFailureSite::BackupRestoreStagingSync,
                    error,
                )
            })?;
        }
        Ok(())
    }

    fn cleanup(
        self,
        primary: Option<&DataBackupRestoreError>,
    ) -> Result<(), DataBackupRestoreError> {
        let Self { directory, files } = self;
        let paths = files
            .values()
            .map(|staged| staged.path.clone())
            .collect::<Vec<_>>();
        drop(files);
        crate::backup_staging::cleanup_private_artifacts(
            paths.iter().map(PathBuf::as_path),
            &directory,
        )
        .map_err(|error| DataBackupRestoreError::cleanup(error, primary))
    }
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub fn restore_local_data_backup_artifact_from_path<W>(
        &self,
        source: &Path,
        recovery_phrase_words: &[(usize, W)],
    ) -> Result<DataBackupRestoreSummary, DataBackupRestoreError>
    where
        W: AsRef<str>,
    {
        self.verify_local_backup_recovery_phrase(recovery_phrase_words)
            .map_err(|error| {
                DataBackupRestoreError::artifact(DataBackupRestoreStage::ArtifactValidation, error)
            })?;
        self.restore_data_backup_artifact_from_path(source)
    }

    pub(crate) fn restore_data_backup_artifact_from_path(
        &self,
        source: &Path,
    ) -> Result<DataBackupRestoreSummary, DataBackupRestoreError> {
        let mut file = File::open(source).map_err(|error| {
            DataBackupRestoreError::io(
                DataBackupRestoreStage::ArtifactValidation,
                crate::IoFailureSite::BackupRestoreArtifactOpen,
                error,
            )
        })?;
        let validated = self
            .read_data_backup_artifact_with_metadata(&mut file, &mut |_| Ok(()))
            .map_err(|error| {
                DataBackupRestoreError::artifact(DataBackupRestoreStage::ArtifactValidation, error)
            })?;
        preflight_restored_image(self.diagnostics, &validated.image)?;
        let mut staged = StagedRestoreFiles::create(
            &validated.image,
            &self.host.backup_restore_staging_root(),
            H::backup_unique_session_suffix,
        )?;
        let result = (|| {
            file.seek(SeekFrom::Start(0)).map_err(|error| {
                DataBackupRestoreError::io(
                    DataBackupRestoreStage::ArtifactStaging,
                    crate::IoFailureSite::BackupRestoreArtifactRewind,
                    error,
                )
            })?;
            let extracted = self
                .read_data_backup_artifact_with_metadata(&mut file, &mut |chunk| {
                    staged.write_chunk(chunk)
                })
                .map_err(|error| {
                    DataBackupRestoreError::artifact(DataBackupRestoreStage::ArtifactStaging, error)
                })?;
            if extracted.backup_id != validated.backup_id
                || extracted.backup_generation != validated.backup_generation
                || extracted.image != validated.image
            {
                return Err(invalid_artifact("backup-restore-artifact-changed"));
            }
            staged.finalize()?;
            self.restore_data_backup_image(
                &validated.backup_id,
                validated.backup_generation,
                &validated.image,
                &staged.files,
            )
        })();
        let cleanup = staged.cleanup(result.as_ref().err());
        match (result, cleanup) {
            (Ok(summary), Ok(())) => {
                for space in &summary.spaces {
                    self.host
                        .refresh_space_derived_records(&space.restored_space_id, None);
                }
                Ok(summary)
            }
            (Err(error), Ok(())) => Err(error),
            (_, Err(error)) => Err(error),
        }
    }

    fn restore_data_backup_image(
        &self,
        backup_id: &str,
        backup_generation: u64,
        image: &DataBackupImage,
        staged_files: &BTreeMap<(facets_sync::SpaceId, String), StagedRestoreFile>,
    ) -> Result<DataBackupRestoreSummary, DataBackupRestoreError> {
        let mut restored_spaces = Vec::with_capacity(image.spaces.len());
        let mut project_count = 0_u64;
        let mut document_count = 0_u64;
        let mut file_count = 0_u64;
        for space in &image.spaces {
            let created = self.host.create_space(CreateSpaceRequest {
                name: space.display_name.clone(),
                client_mutation_id: restore_mutation_id(
                    "space",
                    backup_id,
                    backup_generation,
                    &space.source_space_id,
                ),
                color_tone: Some(space.color_tone.clone()),
            });
            if !matches!(
                created.status,
                SpaceProjectMutationStatus::Applied | SpaceProjectMutationStatus::Replayed
            ) {
                return Err(DataBackupRestoreError::new(
                    DataBackupRestoreStage::SpaceCreate,
                    created
                        .refusal
                        .as_ref()
                        .map(|refusal| refusal.reason())
                        .unwrap_or("backup-restore-space-create-failed"),
                )
                .with_public_reason(
                    created
                        .refusal
                        .as_ref()
                        .map(DataBackupFailureReason::from_space_refusal)
                        .unwrap_or(DataBackupFailureReason::Unavailable),
                ));
            }
            let restored_space_id = created.space_id.ok_or_else(|| {
                DataBackupRestoreError::new(
                    DataBackupRestoreStage::SpaceCreate,
                    "backup-restore-space-id-unavailable",
                )
            })?;
            let mut project_ids = BTreeMap::new();
            let mut projects = space.projects.iter().collect::<Vec<_>>();
            projects.sort_by_key(|project| project.visible_order);
            for project in projects {
                let created = self.host.create_project(CreateProjectRequest {
                    space_id: restored_space_id.clone(),
                    name: project.display_name.clone(),
                    client_mutation_id: restore_mutation_id(
                        "project",
                        backup_id,
                        backup_generation,
                        &project.source_project_id,
                    ),
                    is_pinned: Some(project.is_pinned),
                });
                if !matches!(
                    created.status,
                    SpaceProjectMutationStatus::Applied | SpaceProjectMutationStatus::Replayed
                ) {
                    return Err(DataBackupRestoreError::new(
                        DataBackupRestoreStage::ProjectCreate,
                        created
                            .refusal
                            .as_ref()
                            .map(|refusal| refusal.reason())
                            .unwrap_or("backup-restore-project-create-failed"),
                    )
                    .with_public_reason(
                        created
                            .refusal
                            .as_ref()
                            .map(DataBackupFailureReason::from_space_refusal)
                            .unwrap_or(DataBackupFailureReason::Unavailable),
                    ));
                }
                let restored_project_id = created.project_id.ok_or_else(|| {
                    DataBackupRestoreError::new(
                        DataBackupRestoreStage::ProjectCreate,
                        "backup-restore-project-id-unavailable",
                    )
                })?;
                project_ids.insert(project.source_project_id.clone(), restored_project_id);
                project_count += 1;
            }
            for (index, update_bytes) in space.operational_updates.iter().enumerate() {
                self.restore_operational_update(
                    &restored_space_id,
                    update_bytes.clone(),
                    &restore_mutation_id(
                        &format!("operational-{index}"),
                        backup_id,
                        backup_generation,
                        &space.source_space_id,
                    ),
                )?;
            }
            let remaps =
                operational_project_remap_updates(&space.operational_updates, &project_ids)
                    .map_err(|error| {
                        restored_ydoc_error(
                            self.diagnostics,
                            "backup-restore-operational-data-invalid",
                            error,
                        )
                    })?;
            for (index, update_bytes) in remaps.into_iter().enumerate() {
                self.restore_operational_update(
                    &restored_space_id,
                    update_bytes,
                    &restore_mutation_id(
                        &format!("operational-project-remap-{index}"),
                        backup_id,
                        backup_generation,
                        &space.source_space_id,
                    ),
                )?;
            }
            let mut file_ids = BTreeMap::new();
            for descriptor in &space.files {
                let staged = staged_files
                    .get(&(
                        space.source_space_id.clone().into_string().into(),
                        descriptor.source_file_id.clone(),
                    ))
                    .ok_or_else(|| {
                        DataBackupRestoreError::new(
                            DataBackupRestoreStage::FileReplay,
                            "backup-restore-staged-file-unavailable",
                        )
                    })?;
                let restored_project_id = descriptor
                    .source_project_id
                    .as_ref()
                    .and_then(|id| project_ids.get(id).cloned());
                let identity = restore_identity_digest(
                    backup_id,
                    backup_generation,
                    &descriptor.source_file_id,
                );
                let file_replay_error = |error: crate::FilesRuntimeError| {
                    DataBackupRestoreError::new(
                        DataBackupRestoreStage::FileReplay,
                        error.diagnostic_reason(),
                    )
                    .with_public_reason(DataBackupFailureReason::from_files_error(&error))
                };
                let restored_file_id = match self
                    .host
                    .backup_load_restored_file_id(&restored_space_id, &identity)
                    .map_err(file_replay_error)?
                {
                    Some(restored_file_id) => restored_file_id,
                    None => {
                        let restored_file_id = self
                            .host
                            .restore_file(RestoreFileRequest {
                                space_id: restored_space_id.clone(),
                                project_id: restored_project_id,
                                display_name: descriptor.display_name.clone(),
                                declared_media_type: descriptor.declared_media_type.clone(),
                                staged_path: staged.path.clone(),
                                revision_id: format!("rev-client-{identity}"),
                                upload_job_id: format!("upload-client-{identity}"),
                            })
                            .map_err(file_replay_error)?
                            .file_id;
                        self.host
                            .backup_record_restored_file_id(
                                &restored_space_id,
                                &identity,
                                restored_file_id.clone(),
                            )
                            .map_err(file_replay_error)?;
                        restored_file_id
                    }
                };
                file_ids.insert(descriptor.source_file_id.clone(), restored_file_id);
                file_count += 1;
            }
            for document in &space.documents {
                self.restore_document(
                    backup_id,
                    backup_generation,
                    &restored_space_id,
                    &project_ids,
                    &file_ids,
                    document,
                )?;
                document_count += 1;
            }
            restored_spaces.push(DataBackupRestoredSpace {
                source_space_id: space.source_space_id.clone(),
                restored_space_id,
            });
        }
        Ok(DataBackupRestoreSummary {
            spaces: restored_spaces,
            project_count,
            document_count,
            file_count,
        })
    }

    fn restore_operational_update(
        &self,
        restored_space_id: &facets_sync::SpaceId,
        update_bytes: Vec<u8>,
        client_mutation_id: &str,
    ) -> Result<(), DataBackupRestoreError> {
        let appended = self
            .host
            .append_idempotent_local_opaque_update(
                NewOpaqueUpdate {
                    scope_id: facets_sync::ScopeId::for_space(restored_space_id),
                    stream_id: space_operational_stream_id(&(restored_space_id).clone()),
                    expected_after_sequence: None,
                    update_bytes,
                    origin_id: Some("backup-restore".to_string()),
                },
                client_mutation_id,
            )
            .map_err(|error| {
                DataBackupRestoreError::new(
                    DataBackupRestoreStage::OperationalReplay,
                    error.reason(),
                )
                .with_public_reason(
                    DataBackupFailureReason::data_backup_failure_from_store_error(&error),
                )
            })?;
        self.host
            .maintain_local_ydoc_history_after_save(&appended.update);
        Ok(())
    }

    fn restore_document(
        &self,
        backup_id: &str,
        backup_generation: u64,
        restored_space_id: &facets_sync::SpaceId,
        project_ids: &BTreeMap<String, String>,
        file_ids: &BTreeMap<String, String>,
        document: &DataBackupDocument,
    ) -> Result<(), DataBackupRestoreError> {
        let restored_project_id =
            project_ids
                .get(&document.source_project_id)
                .ok_or_else(|| {
                    DataBackupRestoreError::new(
                        DataBackupRestoreStage::DocumentCreate,
                        "backup-restore-project-mapping-missing",
                    )
                })?;
        let identity =
            restore_identity_digest(backup_id, backup_generation, &document.source_document_id);
        let document_id = format!("document-client-{identity}");
        let binding_key =
            format!("project-document:{restored_space_id}:{restored_project_id}:{document_id}");
        let binding = match self
            .host
            .load_local_surface_binding(&(restored_space_id).clone(), &binding_key)
            .map_err(|error| {
                DataBackupRestoreError::new(DataBackupRestoreStage::DocumentCreate, error.reason())
                    .with_public_reason(
                        DataBackupFailureReason::data_backup_failure_from_store_error(&error),
                    )
            })? {
            Some(binding) => binding,
            None => self
                .host
                .create_project_surface_binding(
                    &(restored_space_id).clone(),
                    restored_project_id,
                    &binding_key,
                    &document_id,
                )
                .map_err(|error| {
                    DataBackupRestoreError::new(
                        DataBackupRestoreStage::DocumentCreate,
                        error.reason(),
                    )
                    .with_public_reason(
                        DataBackupFailureReason::data_backup_failure_from_store_error(&error),
                    )
                })?,
        };
        for (index, update_bytes) in document.updates.iter().enumerate() {
            self.host
                .author_project_document_lane_update(
                    &(restored_space_id).clone(),
                    NewOpaqueUpdate {
                        scope_id: binding.scope_id.clone(),
                        stream_id: binding.stream_id.clone(),
                        expected_after_sequence: None,
                        update_bytes: remap_embedded_file_ids_in_ydoc_update(
                            update_bytes,
                            file_ids,
                        ),
                        origin_id: Some("backup-restore".to_string()),
                    },
                    &restore_mutation_id(
                        &format!("document-{index}"),
                        backup_id,
                        backup_generation,
                        &document.source_document_id,
                    ),
                )
                .map_err(|error| {
                    DataBackupRestoreError::new(
                        DataBackupRestoreStage::DocumentReplay,
                        error.reason(),
                    )
                    .with_public_reason(
                        DataBackupFailureReason::from_authority_reason(error.reason()),
                    )
                })?;
        }
        Ok(())
    }
}

pub(crate) fn preflight_restored_image(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    image: &DataBackupImage,
) -> Result<(), DataBackupRestoreError> {
    if image.format_version != DATA_BACKUP_IMAGE_VERSION {
        return Err(invalid_artifact("backup-restore-image-version-unsupported"));
    }
    let mut space_ids = BTreeSet::new();
    let mut project_ids = BTreeSet::new();
    let mut document_ids = BTreeSet::new();
    let mut file_ids = BTreeSet::new();
    for space in &image.spaces {
        if !space_ids.insert(space.source_space_id.as_str()) {
            return Err(invalid_artifact("backup-restore-space-identity-duplicate"));
        }
        let mut local_project_ids = BTreeMap::new();
        for project in &space.projects {
            if !project_ids.insert(project.source_project_id.as_str()) {
                return Err(invalid_artifact(
                    "backup-restore-project-identity-duplicate",
                ));
            }
            local_project_ids.insert(
                project.source_project_id.clone(),
                project.source_project_id.clone(),
            );
        }
        for update_bytes in &space.operational_updates {
            facets_store::validate_local_native_sync_payload(update_bytes).map_err(|error| {
                diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::ARTIFACT_READ,
                    &error,
                );
                invalid_artifact("backup-restore-operational-update-too-large")
            })?;
        }
        drop(
            operational_project_remap_updates(&space.operational_updates, &local_project_ids)
                .map_err(|error| {
                    restored_ydoc_error(
                        diagnostics,
                        "backup-restore-operational-data-invalid",
                        error,
                    )
                })?,
        );
        for document in &space.documents {
            if !local_project_ids.contains_key(&document.source_project_id)
                || !document_ids.insert(document.source_document_id.as_str())
            {
                return Err(invalid_artifact("backup-restore-document-identity-invalid"));
            }
            validate_restored_ydoc_history(&document.updates).map_err(|error| {
                restored_ydoc_error(diagnostics, "backup-restore-document-data-invalid", error)
            })?;
        }
        for file in &space.files {
            if file.plaintext_size_bytes == 0 || !file_ids.insert(file.source_file_id.as_str()) {
                return Err(invalid_artifact("backup-restore-file-identity-invalid"));
            }
        }
    }
    Ok(())
}

fn restore_mutation_id(
    kind: &str,
    backup_id: &str,
    backup_generation: u64,
    source_id: &str,
) -> String {
    format!(
        "backup-restore-{kind}-{}",
        restore_identity_digest(backup_id, backup_generation, source_id)
    )
}

fn restore_identity_digest(backup_id: &str, backup_generation: u64, source_id: &str) -> String {
    facets_crypto::file_content_sha256_hex(
        format!("facets-data-backup-restore-v1\0{backup_id}\0{backup_generation}\0{source_id}")
            .as_bytes(),
    )
}
