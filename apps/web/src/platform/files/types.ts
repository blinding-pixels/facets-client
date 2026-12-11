import type {
  AssociateFileWithProjectRequestDto,
  CreateFileShareLinkRequestDto,
  FileShareLinkRequestDto,
  FileShareLinkRevokeResponseDto,
  FileShareLinksRequestDto,
  FileShareLinksResponseDto,
  FileShareLinkUrlResponseDto,
  FilesActionResultDto,
  FilesDeleteRequestDto,
  FilesDeleteResponseDto,
  FilesExportRequestDto,
  FilesExportResponseDto,
  FilesMaterializeRequestDto,
  FilesMaterializeResponseDto,
  QueryProjectFilesRequestDto,
  QueryProjectFilesResponseDto,
  QuerySpaceFilesRequestDto,
  QuerySpaceFilesResponseDto,
  FilesOpenExternallyRequestDto,
  FilesOpenExternallyResponseDto,
  FilesPreviewDecisionRequestDto,
  FilesPreviewDecisionResponseDto,
  FileTreeMutationResponseDto,
  MoveFileNodeToTrashRequestDto,
  PrepareDeleteRequestDto,
  PrepareDeleteResponseDto,
  RequestProjectFileUploadRequestDto,
  RequestProjectFileUploadResponseDto,
  RequestSpaceFileUploadRequestDto,
  RequestSpaceFileUploadResponseDto,
  RemoveFileFromProjectRequestDto,
} from "@facets/contracts";

export interface FacetsFilesAdapter {
  querySpaceFiles: (
    request: QuerySpaceFilesRequestDto
  ) => Promise<QuerySpaceFilesResponseDto>;
  queryProjectFiles: (
    request: QueryProjectFilesRequestDto
  ) => Promise<QueryProjectFilesResponseDto>;
  requestProjectFileUpload: (
    request: RequestProjectFileUploadRequestDto
  ) => Promise<RequestProjectFileUploadResponseDto>;
  requestSpaceFileUpload: (
    request: RequestSpaceFileUploadRequestDto
  ) => Promise<RequestSpaceFileUploadResponseDto>;
  associateFileWithProject: (
    request: AssociateFileWithProjectRequestDto
  ) => Promise<FilesActionResultDto>;
  removeFileFromProject: (
    request: RemoveFileFromProjectRequestDto
  ) => Promise<FilesActionResultDto>;
  prepareDelete: (
    request: PrepareDeleteRequestDto
  ) => Promise<PrepareDeleteResponseDto>;
  moveNodeToTrash: (
    request: MoveFileNodeToTrashRequestDto
  ) => Promise<FileTreeMutationResponseDto>;
  materializeFile: (
    request: FilesMaterializeRequestDto
  ) => Promise<FilesMaterializeResponseDto>;
  previewDecision: (
    request: FilesPreviewDecisionRequestDto
  ) => Promise<FilesPreviewDecisionResponseDto>;
  openExternally: (
    request: FilesOpenExternallyRequestDto
  ) => Promise<FilesOpenExternallyResponseDto>;
  exportFile: (request: FilesExportRequestDto) => Promise<FilesExportResponseDto>;
  deleteFile: (request: FilesDeleteRequestDto) => Promise<FilesDeleteResponseDto>;
  withdrawUpload: (request: FilesDeleteRequestDto) => Promise<FilesActionResultDto>;
  createShareLink: (request: CreateFileShareLinkRequestDto) => Promise<FileShareLinkUrlResponseDto>;
  shareLinks: (request: FileShareLinksRequestDto) => Promise<FileShareLinksResponseDto>;
  copyShareLink: (request: FileShareLinkRequestDto) => Promise<FileShareLinkUrlResponseDto>;
  revokeShareLink: (request: FileShareLinkRequestDto) => Promise<FileShareLinkRevokeResponseDto>;
}

export type {
  CreateFileShareLinkRequestDto,
  FileShareLinkRequestDto,
  FileShareLinkRevokeResponseDto,
  FileShareLinksRequestDto,
  FileShareLinksResponseDto,
  FileShareLinkUrlResponseDto,
  FileTreeMutationResponseDto,
  MoveFileNodeToTrashRequestDto,
  AssociateFileWithProjectRequestDto,
  FilesActionResultDto,
  FilesDeleteRequestDto,
  FilesDeleteResponseDto,
  FilesExportRequestDto,
  FilesExportResponseDto,
  FilesManifestSummaryDto,
  FilesManifestMaterializationStateDto,
  FilesMaterializeRequestDto,
  FilesMaterializeResponseDto,
  FilesOpenExternallyRequestDto,
  FilesOpenExternallyResponseDto,
  FilesPreviewDecisionRequestDto,
  FilesPreviewDecisionResponseDto,
  PrepareDeleteRequestDto,
  PrepareDeleteResponseDto,
  QueryProjectFilesRequestDto,
  QueryProjectFilesResponseDto,
  QuerySpaceFilesRequestDto,
  QuerySpaceFilesResponseDto,
  RequestProjectFileUploadRequestDto,
  RequestProjectFileUploadResponseDto,
  RequestSpaceFileUploadRequestDto,
  RequestSpaceFileUploadResponseDto,
  RemoveFileFromProjectRequestDto,
} from "@facets/contracts";
