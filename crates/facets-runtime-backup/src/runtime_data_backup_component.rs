use crate::RuntimeStoreAccessError;
use facets_store::space_operational_stream_id;
use facets_store::{
    RestoredYdocError, SpaceAuthorityState, SpaceMembershipState, SpaceRole,
    PROJECT_DOCUMENT_BINDING_PREFIX,
};
use serde::{Deserialize, Serialize};

pub const DATA_BACKUP_IMAGE_VERSION: u16 = 1;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupImage {
    pub format_version: u16,
    pub spaces: Vec<DataBackupSpace>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupSpace {
    pub source_space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub color_tone: String,
    pub projects: Vec<DataBackupProject>,
    pub operational_updates: Vec<Vec<u8>>,
    pub documents: Vec<DataBackupDocument>,
    pub files: Vec<DataBackupFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupProject {
    pub source_project_id: String,
    pub display_name: String,
    pub is_pinned: bool,
    pub visible_order: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupDocument {
    pub source_project_id: String,
    pub source_document_id: String,
    pub updates: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBackupFile {
    pub source_file_id: String,
    pub source_project_id: Option<String>,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataBackupImageError {
    AccountUnavailable(&'static str),
    StoreUnavailable(RuntimeStoreAccessError),
    InvalidLocalData(&'static str),
    FilesUnavailable(crate::FilesRuntimeError),
}

impl DataBackupImageError {
    pub fn reason(&self) -> &str {
        match self {
            Self::AccountUnavailable(reason) | Self::InvalidLocalData(reason) => reason,
            Self::StoreUnavailable(error) => error.reason(),
            Self::FilesUnavailable(error) => error.reason(),
        }
    }
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub(crate) fn capture_data_backup_image(
        &self,
    ) -> Result<DataBackupImage, DataBackupImageError> {
        self.host
            .ensure_local_store_open()
            .map_err(map_store_error)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|error| {
                let _source_error = error;
                DataBackupImageError::AccountUnavailable("backup-account-binding-lock-unavailable")
            })?
            .clone()
            .ok_or(DataBackupImageError::AccountUnavailable(
                "backup-account-binding-unavailable",
            ))?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| DataBackupImageError::StoreUnavailable(error.into()))?;
        let structures = store
            .list_visible_host_space_structure_records()
            .map_err(map_store_error)?;
        let mut spaces = Vec::new();
        for structure in structures {
            let authority = store
                .load_space_authority_record(&structure.space_id)
                .map_err(map_store_error)?;
            let members = store
                .load_space_member_authority_records(&structure.space_id)
                .map_err(map_store_error)?;
            if !is_solo_owned_space(
                authority.as_ref().map(|record| record.authority_state),
                &members,
                &binding.account_id,
                &structure.owner_account_subject,
            ) {
                continue;
            }
            spaces.push(capture_space(
                self.diagnostics,
                self.host,
                &mut **store,
                structure,
            )?);
        }
        drop(store);
        attach_backup_files(
            &mut spaces,
            self.host
                .backup_list_file_manifest_rows()
                .map_err(map_files_error)?,
        )?;
        Ok(DataBackupImage {
            format_version: DATA_BACKUP_IMAGE_VERSION,
            spaces,
        })
    }
}

fn is_solo_owned_space(
    state: Option<SpaceAuthorityState>,
    members: &[facets_store::StoredSpaceMemberAuthorityRecord],
    account_id: &str,
    owner_account_subject: &str,
) -> bool {
    let active = members
        .iter()
        .filter(|member| member.membership_state == SpaceMembershipState::Active)
        .collect::<Vec<_>>();
    state == Some(SpaceAuthorityState::Active)
        && owner_account_subject == account_id
        && active.len() == 1
        && active.first().is_some_and(|member| {
            member.account_subject == account_id && member.role == SpaceRole::Owner
        })
}

fn capture_space(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    host: &(impl BackupRuntimeHost + ?Sized),
    store: &mut dyn crate::LocalRuntimeStore,
    structure: facets_store::StoredHostSpaceStructureRecord,
) -> Result<DataBackupSpace, DataBackupImageError> {
    let stored_projects = store
        .list_host_project_structure_records(&structure.space_id)
        .map_err(map_store_error)?;
    let projects = stored_projects
        .iter()
        .map(|project| DataBackupProject {
            source_project_id: project.project_id.clone(),
            display_name: project.display_name.clone(),
            is_pinned: project.is_pinned,
            visible_order: project.visible_order,
        })
        .collect();
    let mut operational_updates: Vec<Vec<u8>> = store
        .replay_updates(
            &facets_sync::ScopeId::for_space(&structure.space_id),
            &space_operational_stream_id(&structure.space_id),
            None,
            None,
        )
        .map_err(map_store_error)?
        .into_iter()
        .map(|update| update.update_bytes)
        .collect();
    let project_ids = stored_projects
        .iter()
        .map(|project| (project.project_id.clone(), project.project_id.clone()))
        .collect();
    let remaps =
        facets_store::operational_project_remap_updates(&operational_updates, &project_ids)
            .map_err(|error| {
                crate::backup_restore::record_restored_ydoc_decode_cause(diagnostics, &error);
                DataBackupImageError::InvalidLocalData(match error {
                    RestoredYdocError::UpdateDecode { .. } => {
                        "backup-operational-update-decode-invalid"
                    }
                    RestoredYdocError::UpdateApply => "backup-operational-update-apply-invalid",
                    RestoredYdocError::OperationalRecordInvalid => {
                        "backup-operational-record-invalid"
                    }
                    RestoredYdocError::RemapUpdateTooLarge => {
                        "backup-operational-remap-update-too-large"
                    }
                })
            })?;
    operational_updates.extend(remaps);
    let bindings = store
        .list_surface_bindings(
            &facets_sync::ScopeId::for_space(&structure.space_id),
            PROJECT_DOCUMENT_BINDING_PREFIX,
        )
        .map_err(map_store_error)?;
    let mut documents = Vec::with_capacity(bindings.len());
    for binding in bindings {
        let source_project_id = host
            .backup_source_project_id_from_binding(
                &facets_sync::ScopeId::for_space(&structure.space_id),
                &binding,
            )
            .filter(|project_id| project_ids.contains_key(project_id))
            .ok_or(DataBackupImageError::InvalidLocalData(
                "backup-project-document-binding-invalid",
            ))?;
        let updates = store
            .replay_updates(
                &facets_sync::ScopeId::for_space(&structure.space_id),
                &binding.stream_id,
                None,
                None,
            )
            .map_err(map_store_error)?
            .into_iter()
            .map(|update| update.update_bytes)
            .collect();
        documents.push(DataBackupDocument {
            source_project_id,
            source_document_id: binding.display_id,
            updates,
        });
    }
    Ok(DataBackupSpace {
        source_space_id: structure.space_id,
        display_name: structure.display_name,
        color_tone: structure.color_tone,
        projects,
        operational_updates,
        documents,
        files: Vec::new(),
    })
}

fn attach_backup_files(
    spaces: &mut [DataBackupSpace],
    manifests: Vec<facets_store::StoredFileManifestRow>,
) -> Result<(), DataBackupImageError> {
    let space_indexes = spaces
        .iter()
        .enumerate()
        .map(|(index, space)| (space.source_space_id.clone(), index))
        .collect::<std::collections::BTreeMap<_, _>>();
    for manifest in manifests {
        let Some(index) = space_indexes.get(manifest.space_id.as_str()).copied() else {
            continue;
        };
        let Some(space) = spaces.get_mut(index) else {
            return Err(DataBackupImageError::InvalidLocalData(
                "backup-file-space-binding-invalid",
            ));
        };
        let source_project_id =
            project_id_in_backup_space(manifest.source_project_id, &space.projects);
        space.files.push(DataBackupFile {
            source_file_id: manifest.file_id,
            source_project_id,
            display_name: manifest.display_name,
            declared_media_type: manifest.declared_media_type,
            extension_hint: manifest.extension_hint,
            plaintext_size_bytes: manifest.plaintext_size_bytes,
        });
    }
    for space in spaces {
        space
            .files
            .sort_by(|left, right| left.source_file_id.cmp(&right.source_file_id));
    }
    Ok(())
}

fn map_store_error(error: impl Into<RuntimeStoreAccessError>) -> DataBackupImageError {
    let error = error.into();
    match error {
        RuntimeStoreAccessError::Store(facets_store::StoreError::InvalidEnvelope { .. }) => {
            DataBackupImageError::InvalidLocalData(error.reason())
        }
        _ => DataBackupImageError::StoreUnavailable(error),
    }
}

fn map_files_error(error: crate::FilesRuntimeError) -> DataBackupImageError {
    DataBackupImageError::FilesUnavailable(error)
}

pub(crate) fn project_id_in_backup_space(
    project_id: Option<String>,
    projects: &[DataBackupProject],
) -> Option<String> {
    project_id.filter(|id| {
        projects
            .iter()
            .any(|project| &project.source_project_id == id)
    })
}

#[path = "backup/backup_runtime_host.rs"]
mod backup_runtime_host;
pub use backup_runtime_host::BackupRuntimeHost;

pub struct RuntimeBackup<'a, H: BackupRuntimeHost + ?Sized> {
    pub(crate) authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    pub(crate) store: &'a crate::LocalStoreHandle,
    pub(crate) diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    pub(crate) vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
    pub(crate) host: &'a H,
}

impl<'a, H: BackupRuntimeHost + ?Sized> RuntimeBackup<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            vault_bootstrap_store,
            host,
        }
    }
}

#[path = "backup/backup_object_broker_port.rs"]
mod backup_object_broker_port;
pub use backup_object_broker_port::BackupObjectBrokerPort;

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn backup_capture_data_backup_image_for_test(
        &self,
    ) -> Result<DataBackupImage, DataBackupImageError> {
        self.capture_data_backup_image()
    }
}
