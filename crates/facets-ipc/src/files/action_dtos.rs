use super::{Deserialize, FilesManifestSummaryDto, FilesUnavailableReasonDto, Serialize};
use facets_sync::SpaceId;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RequestProjectFileUploadRequestDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RequestSpaceFileUploadRequestDto {
    pub space_id: SpaceId,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RequestProjectFileUploadResponseDto {
    pub status: FilesActionStatusDto,
    pub client_mutation_id: Option<String>,
    pub mutation_kind: Option<String>,
    pub generation: Option<crate::HostMutationGenerationDto>,
    pub file: Option<FilesManifestSummaryDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

pub type RequestSpaceFileUploadResponseDto = RequestProjectFileUploadResponseDto;

pub type FilesMaterializeRequestDto = super::manifest_dtos::FilesFileIdentityDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesMaterializeResponseDto {
    pub file: Option<FilesManifestSummaryDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
    #[serde(skip_serializing)]
    pub diagnostic_reason: Option<String>,
}

pub type FilesPreviewDecisionRequestDto = super::manifest_dtos::FilesFileIdentityDto;
pub type FilesOpenExternallyRequestDto = super::manifest_dtos::FilesFileIdentityDto;
pub type FilesExportRequestDto = super::manifest_dtos::FilesFileIdentityDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesDeleteRequestDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub client_mutation_id: String,
}

pub type FilesWithdrawUploadRequestDto = FilesDeleteRequestDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AssociateFileWithProjectRequestDto {
    pub space_id: SpaceId,
    pub file_id: String,
    pub project_id: String,
    pub client_mutation_id: String,
}

pub type RemoveFileFromProjectRequestDto = AssociateFileWithProjectRequestDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PrepareDeleteRequestDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesDeleteConfirmationAssociatedProjectDto {
    pub project_id: String,
    pub name: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesDeleteConfirmationDocumentDto {
    pub project_id: String,
    pub document_id: String,
    pub title: Option<String>,
}

impl From<facets_runtime::DocumentFileUsage> for FilesDeleteConfirmationDocumentDto {
    fn from(usage: facets_runtime::DocumentFileUsage) -> Self {
        Self {
            project_id: usage.project_id,
            document_id: usage.document_id,
            title: usage.title,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesDeleteConfirmationSummaryDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub display_name: String,
    pub other_associated_projects: Vec<FilesDeleteConfirmationAssociatedProjectDto>,
    pub used_in_documents: Vec<FilesDeleteConfirmationDocumentDto>,
    pub delete_allowed: bool,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PrepareDeleteResponseDto {
    pub summary: Option<FilesDeleteConfirmationSummaryDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FilesPreviewDispositionDto {
    InApp,
    ExternalOnly,
    Blocked,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesPreviewDecisionResponseDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub preview_disposition: FilesPreviewDispositionDto,
    pub open_externally_allowed: bool,
    pub export_allowed: bool,
    pub quarantine_required: bool,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FilesActionStatusDto {
    Applied,
    QuotaDenied,
    UploadDenied,
    DeleteDenied,
    ProviderDenied,
    CloudDenied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FilesUploadStateDto {
    Pending,
    Uploading,
    Finalizing,
    Durable,
    Retryable,
    FailedClosed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FilesActionResultDto {
    pub file_id: String,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub status: FilesActionStatusDto,
    pub client_mutation_id: Option<String>,
    pub mutation_kind: Option<String>,
    pub generation: Option<crate::HostMutationGenerationDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

pub type FilesOpenExternallyResponseDto = FilesActionResultDto;
pub type FilesExportResponseDto = FilesActionResultDto;
pub type FilesDeleteResponseDto = FilesActionResultDto;
