use super::{
    Deserialize, FileEmbedAvailability, FileEmbedDisplay, FileEmbedLocalImage, FileEmbedOpenAction,
    FileEmbedSummary, FilesFileActionDto, FilesUnavailableReasonDto, Serialize,
};
use crate::ProjectDocumentScopeDto;
use facets_sync::SpaceId;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileEmbedDto {
    pub space_id: SpaceId,
    pub file_id: String,
    pub display_name: String,
    pub size_bytes: u64,
    pub extension_hint: Option<String>,
    pub availability: FileEmbedAvailabilityDto,
    pub original: FileEmbedOriginalDto,
    pub open_action: FileEmbedOpenActionDto,
    pub display: FileEmbedDisplayDto,
    pub permitted_actions: Vec<FilesFileActionDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileEmbedAvailabilityDto {
    Live,
    BeingAdded,
    Deleted,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileEmbedOriginalDto {
    Available,
    Uploading,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileEmbedOpenActionDto {
    ViewInApp,
    OpenInDefaultApp,
    SaveCopyOnly,
    Unavailable { reason: FilesUnavailableReasonDto },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileEmbedLocalImageDto {
    Original,
    Preview,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileEmbedPreviewSizeDto {
    pub pixel_width: u32,
    pub pixel_height: u32,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileEmbedDisplayDto {
    Image {
        pixel_width: u32,
        pixel_height: u32,
        local: FileEmbedLocalImageDto,
    },
    Pdf {
        page_count: Option<u32>,
        preview: Option<FileEmbedPreviewSizeDto>,
    },
    Attachment,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryFileEmbedsRequestDto {
    pub space_id: SpaceId,
    pub file_ids: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryFileEmbedsResponseDto {
    pub embeds: Vec<FileEmbedDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum EmbedFileSourceDto {
    ExistingFile { file_id: String },
    PastedFile { file_name: String, bytes: String },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EmbedFileRequestDto {
    pub scope: ProjectDocumentScopeDto,
    pub client_mutation_id: String,
    pub document_title: String,
    pub source: EmbedFileSourceDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum EmbedNativeFilesSourceDto {
    Clipboard,
    Drop { drop_id: String },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EmbedNativeFilesRequestDto {
    pub scope: ProjectDocumentScopeDto,
    pub client_mutation_id: String,
    pub document_title: String,
    pub source: EmbedNativeFilesSourceDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EmbedNativeFilesResponseDto {
    pub results: Vec<EmbedFileResponseDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EmbedFileResponseDto {
    pub embed: Option<FileEmbedDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

impl From<FileEmbedSummary> for FileEmbedDto {
    fn from(summary: FileEmbedSummary) -> Self {
        Self {
            space_id: summary.space_id,
            file_id: summary.file_id,
            display_name: summary.display_name,
            size_bytes: summary.size_bytes,
            extension_hint: summary.extension_hint,
            availability: match summary.availability {
                FileEmbedAvailability::Live => FileEmbedAvailabilityDto::Live,
                FileEmbedAvailability::BeingAdded => FileEmbedAvailabilityDto::BeingAdded,
                FileEmbedAvailability::Deleted => FileEmbedAvailabilityDto::Deleted,
            },
            original: if summary.original_available {
                FileEmbedOriginalDto::Available
            } else {
                FileEmbedOriginalDto::Uploading
            },
            open_action: match summary.open_action {
                FileEmbedOpenAction::ViewInApp => FileEmbedOpenActionDto::ViewInApp,
                FileEmbedOpenAction::OpenInDefaultApp => FileEmbedOpenActionDto::OpenInDefaultApp,
                FileEmbedOpenAction::SaveCopyOnly => FileEmbedOpenActionDto::SaveCopyOnly,
                FileEmbedOpenAction::OriginalUploading => FileEmbedOpenActionDto::Unavailable {
                    reason: FilesUnavailableReasonDto::OriginalUploading,
                },
                FileEmbedOpenAction::Unavailable => FileEmbedOpenActionDto::Unavailable {
                    reason: FilesUnavailableReasonDto::Unavailable,
                },
            },
            display: match summary.display {
                FileEmbedDisplay::Image {
                    pixel_width,
                    pixel_height,
                    local,
                } => FileEmbedDisplayDto::Image {
                    pixel_width,
                    pixel_height,
                    local: match local {
                        FileEmbedLocalImage::Original => FileEmbedLocalImageDto::Original,
                        FileEmbedLocalImage::Preview => FileEmbedLocalImageDto::Preview,
                    },
                },
                FileEmbedDisplay::Pdf {
                    page_count,
                    preview,
                } => FileEmbedDisplayDto::Pdf {
                    page_count,
                    preview: preview.map(|(pixel_width, pixel_height)| FileEmbedPreviewSizeDto {
                        pixel_width,
                        pixel_height,
                    }),
                },
                FileEmbedDisplay::Attachment => FileEmbedDisplayDto::Attachment,
            },
            permitted_actions: summary
                .permitted_actions
                .into_iter()
                .map(FilesFileActionDto::from)
                .collect(),
        }
    }
}
