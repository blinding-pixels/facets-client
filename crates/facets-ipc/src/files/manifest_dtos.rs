use super::{
    Deserialize, FileAction, FileManifestSummary, FileUploadDurabilityState,
    FilesUnavailableReasonDto, FilesUploadStateDto, Serialize,
};
use facets_sync::SpaceId;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesFileIdentityDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectFilesRequestDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceFilesRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FilesManifestMaterializationStateDto {
    NotMaterialized,
    Materialized,
    EvictionPending,
    Revoked,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FilesFileActionDto {
    Rename,
    Move,
    Trash,
    Restore,
    AddToProject,
    RemoveFromProject,
    DeletePermanently,
    WithdrawUpload,
    ShareLink,
    ShareView,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesManifestSummaryDto {
    pub file_id: String,
    pub revision_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub origin_project_id: Option<String>,
    pub associated_project_ids: Vec<String>,
    pub associated_projects: Vec<FilesManifestAssociatedProjectDto>,
    pub parent_folder_id: String,
    pub permitted_actions: Vec<FilesFileActionDto>,
    pub display_name: String,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
    pub materialization_state: FilesManifestMaterializationStateDto,
    pub upload_state: FilesUploadStateDto,
    pub upload_progress_percent: Option<u8>,
    pub upload_waits_for_storage: bool,
    pub upload_state_generation: Option<u64>,
    pub updated_at: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesManifestAssociatedProjectDto {
    pub project_id: String,
    pub name: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectFilesResponseDto {
    pub files: Vec<FilesManifestSummaryDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

pub type QuerySpaceFilesResponseDto = QueryProjectFilesResponseDto;

impl From<FileManifestSummary> for FilesManifestSummaryDto {
    fn from(summary: FileManifestSummary) -> Self {
        Self {
            file_id: summary.file_id,
            revision_id: summary.revision_id,
            space_id: summary.space_id,
            source_project_id: summary.origin_project_id.clone(),
            origin_project_id: summary.origin_project_id,
            associated_project_ids: summary.associated_project_ids,
            associated_projects: summary
                .associated_projects
                .into_iter()
                .map(|project| FilesManifestAssociatedProjectDto {
                    project_id: project.project_id,
                    name: project.name,
                })
                .collect(),
            parent_folder_id: summary.parent_folder_id,
            permitted_actions: summary
                .permitted_actions
                .into_iter()
                .map(FilesFileActionDto::from)
                .collect(),
            display_name: summary.display_name,
            declared_media_type: summary.declared_media_type,
            extension_hint: summary.extension_hint,
            plaintext_size_bytes: summary.plaintext_size_bytes,
            materialization_state: match summary.materialization_state {
                facets_store::FileMaterializationState::NotMaterialized => {
                    FilesManifestMaterializationStateDto::NotMaterialized
                }
                facets_store::FileMaterializationState::Materialized => {
                    FilesManifestMaterializationStateDto::Materialized
                }
                facets_store::FileMaterializationState::EvictionPending => {
                    FilesManifestMaterializationStateDto::EvictionPending
                }
                facets_store::FileMaterializationState::Revoked => {
                    FilesManifestMaterializationStateDto::Revoked
                }
            },
            upload_state: match summary.upload_state {
                FileUploadDurabilityState::Pending => FilesUploadStateDto::Pending,
                FileUploadDurabilityState::Uploading => FilesUploadStateDto::Uploading,
                FileUploadDurabilityState::Finalizing => FilesUploadStateDto::Finalizing,
                FileUploadDurabilityState::Durable => FilesUploadStateDto::Durable,
                FileUploadDurabilityState::Retryable => FilesUploadStateDto::Retryable,
                FileUploadDurabilityState::FailedClosed => FilesUploadStateDto::FailedClosed,
            },
            upload_progress_percent: summary.upload_progress_percent,
            upload_waits_for_storage: summary.upload_waits_for_storage,
            upload_state_generation: summary.upload_state_generation,
            updated_at: summary.updated_at,
        }
    }
}

impl From<FileAction> for FilesFileActionDto {
    fn from(action: FileAction) -> Self {
        match action {
            FileAction::Rename => Self::Rename,
            FileAction::Move => Self::Move,
            FileAction::Trash => Self::Trash,
            FileAction::Restore => Self::Restore,
            FileAction::AddToProject => Self::AddToProject,
            FileAction::RemoveFromProject => Self::RemoveFromProject,
            FileAction::DeletePermanently => Self::DeletePermanently,
            FileAction::WithdrawUpload => Self::WithdrawUpload,
            FileAction::ShareLink => Self::ShareLink,
            FileAction::ShareView => Self::ShareView,
        }
    }
}
