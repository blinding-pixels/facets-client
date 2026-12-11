import type {
  AssociateFileWithProjectRequestDto,
  FilesActionResultDto,
  FilesFileIdentityDto,
  QueryProjectFilesResponseDto,
  RequestProjectFileUploadResponseDto,
} from "../generated/files";

export type {
  AssociateFileWithProjectRequestDto,
  CreateFileFolderRequestDto,
  EmbedFileRequestDto,
  EmbedFileResponseDto,
  EmbedFileSourceDto,
  EmbedNativeFilesRequestDto,
  EmbedNativeFilesResponseDto,
  EmbedNativeFilesSourceDto,
  FileEmbedAvailabilityDto,
  FileEmbedDisplayDto,
  FileEmbedDto,
  FileEmbedLocalImageDto,
  FileEmbedOpenActionDto,
  FileEmbedOriginalDto,
  FileEmbedPreviewSizeDto,
  FileTreeFolderLinkDto,
  CreateFileShareLinkRequestDto,
  FileShareAccessDto,
  FileShareLinkDto,
  FileShareLinkRequestDto,
  FileShareLinkRevokeResponseDto,
  FileShareLinkUnavailableReasonDto,
  FileShareLinkUrlResponseDto,
  FileShareLinksRequestDto,
  FileShareLinksResponseDto,
  QueryFileEmbedsRequestDto,
  QueryFileEmbedsResponseDto,
  FileTreeMutationResponseDto,
  FileTreeNodeKindDto,
  FileTreeNodeSummaryDto,
  FileTreeProjectionDto,
  FilesActionResultDto,
  FilesActionStatusDto,
  FilesDeleteConfirmationAssociatedProjectDto,
  FilesDeleteConfirmationDocumentDto,
  FilesDeleteConfirmationSummaryDto,
  FilesDeleteRequestDto,
  FilesFileActionDto,
  FilesFileIdentityDto,
  FilesManifestAssociatedProjectDto,
  FilesManifestMaterializationStateDto,
  FilesManifestSummaryDto,
  FilesMaterializeResponseDto,
  FilesPreviewDecisionResponseDto,
  FilesPreviewDispositionDto,
  FilesUnavailableReasonDto,
  FilesUploadStateDto,
  MoveFileNodeRequestDto,
  MoveFileNodeToTrashRequestDto,
  PrepareDeleteRequestDto,
  PrepareDeleteResponseDto,
  QueryFileTreeRequestDto,
  QueryFileTreeResponseDto,
  QueryProjectFilesRequestDto,
  QueryProjectFilesResponseDto,
  QuerySpaceFilesRequestDto,
  RenameFileNodeRequestDto,
  RequestProjectFileUploadRequestDto,
  RequestProjectFileUploadResponseDto,
  RequestSpaceFileUploadRequestDto,
  RestoreFileNodeFromTrashRequestDto,
} from "../generated/files";

export const FACETS_FILES_COMMANDS = {
  querySpaceFiles: "facets_files_query_space_files",
  queryProjectFiles: "facets_files_query_project_files",
  queryTree: "facets_files_query_tree",
  createFolder: "facets_files_create_folder",
  renameNode: "facets_files_rename_node",
  moveNode: "facets_files_move_node",
  moveNodeToTrash: "facets_files_move_node_to_trash",
  restoreNodeFromTrash: "facets_files_restore_node_from_trash",
  requestSpaceFileUpload: "facets_files_request_space_file_upload",
  requestProjectFileUpload: "facets_files_request_project_file_upload",
  associateFileWithProject: "facets_files_associate_file_with_project",
  removeFileFromProject: "facets_files_remove_file_from_project",
  prepareDelete: "facets_files_prepare_delete",
  materializeFile: "facets_files_materialize",
  previewDecision: "facets_files_preview_decision",
  openExternally: "facets_files_open_externally",
  exportFile: "facets_files_export",
  deleteFilePermanently: "facets_files_delete_permanently",
  withdrawUpload: "facets_files_withdraw_upload",
  createShareLink: "facets_files_create_share_link",
  shareLinks: "facets_files_share_links",
  copyShareLink: "facets_files_copy_share_link",
  revokeShareLink: "facets_files_revoke_share_link",
} as const;

export const FACETS_ENCRYPTED_FILE_FRAME_CAP_BYTES = 8 * 1024 * 1024;

export const FACETS_FILE_REVISION_OBJECT_DURABILITY =
  "relay-owned-encrypted-revision-object-through-edge" as const;

export const FILES_UPLOAD_STATES = [
  "pending",
  "uploading",
  "finalizing",
  "durable",
  "retryable",
  "failed-closed",
] as const;

export const FILE_TREE_NODE_KINDS = [
  "space-root",
  "folder",
  "file",
  "trash",
] as const;

export type QuerySpaceFilesResponseDto = QueryProjectFilesResponseDto;
export type RequestSpaceFileUploadResponseDto =
  RequestProjectFileUploadResponseDto;
export type FilesMaterializeRequestDto = FilesFileIdentityDto;
export type FilesPreviewDecisionRequestDto = FilesFileIdentityDto;
export type FilesOpenExternallyRequestDto = FilesFileIdentityDto;
export type FilesOpenExternallyResponseDto = FilesActionResultDto;
export type FilesExportRequestDto = FilesFileIdentityDto;
export type FilesExportResponseDto = FilesActionResultDto;
export type RemoveFileFromProjectRequestDto =
  AssociateFileWithProjectRequestDto;
export type FilesDeleteResponseDto = FilesActionResultDto;
