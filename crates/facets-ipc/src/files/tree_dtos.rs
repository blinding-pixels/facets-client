use super::{
    Deserialize, FileTreeNodeSummary, FileTreeProjection, FilesActionStatusDto, FilesFolderLinkV1,
    FilesUnavailableReasonDto, Serialize,
};
use facets_sync::SpaceId;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryFileTreeRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileTreeNodeKindDto {
    SpaceRoot,
    Folder,
    File,
    Trash,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileTreeNodeSummaryDto {
    pub space_id: SpaceId,
    pub node_id: String,
    pub parent_node_id: Option<String>,
    pub kind: FileTreeNodeKindDto,
    pub file_id: Option<String>,
    pub display_name: String,
    pub sibling_order_key: String,
    pub trashed: bool,
    pub link: Option<FileTreeFolderLinkDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileTreeFolderLinkDto {
    Project {
        project_id: String,
    },
    Document {
        project_id: String,
        document_id: String,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileTreeProjectionDto {
    pub space_id: SpaceId,
    pub root_node_id: String,
    pub trash_node_id: String,
    pub nodes: Vec<FileTreeNodeSummaryDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryFileTreeResponseDto {
    pub tree: Option<FileTreeProjectionDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateFileFolderRequestDto {
    pub space_id: SpaceId,
    pub parent_node_id: String,
    pub display_name: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RenameFileNodeRequestDto {
    pub space_id: SpaceId,
    pub node_id: String,
    pub display_name: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MoveFileNodeRequestDto {
    pub space_id: SpaceId,
    pub node_id: String,
    pub new_parent_node_id: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MoveFileNodeToTrashRequestDto {
    pub space_id: SpaceId,
    pub node_id: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RestoreFileNodeFromTrashRequestDto {
    pub space_id: SpaceId,
    pub node_id: String,
    pub restored_parent_node_id: String,
    pub sibling_order_key: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileTreeMutationResponseDto {
    pub status: FilesActionStatusDto,
    pub client_mutation_id: Option<String>,
    pub mutation_kind: Option<String>,
    pub generation: Option<crate::HostMutationGenerationDto>,
    pub tree: Option<FileTreeProjectionDto>,
    pub unavailable_reason: Option<FilesUnavailableReasonDto>,
}

impl From<FileTreeProjection> for FileTreeProjectionDto {
    fn from(projection: FileTreeProjection) -> Self {
        Self {
            space_id: projection.space_id,
            root_node_id: projection.root_node_id,
            trash_node_id: projection.trash_node_id,
            nodes: projection.nodes.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<FileTreeNodeSummary> for FileTreeNodeSummaryDto {
    fn from(summary: FileTreeNodeSummary) -> Self {
        Self {
            space_id: summary.space_id,
            node_id: summary.node_id,
            parent_node_id: summary.parent_node_id,
            kind: match summary.kind {
                facets_store::FileTreeNodeKind::SpaceRoot => FileTreeNodeKindDto::SpaceRoot,
                facets_store::FileTreeNodeKind::Folder => FileTreeNodeKindDto::Folder,
                facets_store::FileTreeNodeKind::File => FileTreeNodeKindDto::File,
                facets_store::FileTreeNodeKind::Trash => FileTreeNodeKindDto::Trash,
            },
            file_id: summary.file_id,
            display_name: summary.display_name,
            sibling_order_key: summary.sibling_order_key,
            trashed: summary.trashed,
            link: summary.link.map(|link| match link {
                FilesFolderLinkV1::Project { project_id } => {
                    FileTreeFolderLinkDto::Project { project_id }
                }
                FilesFolderLinkV1::Document {
                    project_id,
                    document_id,
                } => FileTreeFolderLinkDto::Document {
                    project_id,
                    document_id,
                },
            }),
        }
    }
}
