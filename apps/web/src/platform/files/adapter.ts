import type { FacetsIpcTransport } from "../ipc";
import type {
  CreateFileShareLinkRequestDto,
  FileShareLinkRequestDto,
  FileShareLinkRevokeResponseDto,
  FileShareLinksRequestDto,
  FileShareLinksResponseDto,
  FileShareLinkUrlResponseDto,
  FileTreeMutationResponseDto,
  MoveFileNodeToTrashRequestDto,
  FilesDeleteRequestDto,
  FilesDeleteResponseDto,
  FilesExportRequestDto,
  FilesExportResponseDto,
  FilesMaterializeRequestDto,
  FilesMaterializeResponseDto,
  FilesOpenExternallyRequestDto,
  FilesOpenExternallyResponseDto,
  FilesPreviewDecisionRequestDto,
  FilesPreviewDecisionResponseDto,
  AssociateFileWithProjectRequestDto,
  PrepareDeleteRequestDto,
  PrepareDeleteResponseDto,
  QueryProjectFilesRequestDto,
  QueryProjectFilesResponseDto,
  QuerySpaceFilesRequestDto,
  QuerySpaceFilesResponseDto,
  RemoveFileFromProjectRequestDto,
  RequestProjectFileUploadRequestDto,
  RequestProjectFileUploadResponseDto,
  RequestSpaceFileUploadRequestDto,
  RequestSpaceFileUploadResponseDto,
  FilesActionResultDto,
  FacetsFilesAdapter,
} from "./types";
import { FACETS_FILES_COMMANDS } from "@facets/contracts";

export const createFacetsFilesAdapter = (ipc: FacetsIpcTransport): FacetsFilesAdapter => ({
  querySpaceFiles: (
    request: QuerySpaceFilesRequestDto
  ): Promise<QuerySpaceFilesResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.querySpaceFiles, { request }),
  queryProjectFiles: (
    request: QueryProjectFilesRequestDto
  ): Promise<QueryProjectFilesResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.queryProjectFiles, { request }),
  requestProjectFileUpload: (
    request: RequestProjectFileUploadRequestDto
  ): Promise<RequestProjectFileUploadResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.requestProjectFileUpload, { request }),
  requestSpaceFileUpload: (
    request: RequestSpaceFileUploadRequestDto
  ): Promise<RequestSpaceFileUploadResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.requestSpaceFileUpload, { request }),
  associateFileWithProject: (
    request: AssociateFileWithProjectRequestDto
  ): Promise<FilesActionResultDto> =>
    ipc.send(FACETS_FILES_COMMANDS.associateFileWithProject, { request }),
  removeFileFromProject: (
    request: RemoveFileFromProjectRequestDto
  ): Promise<FilesActionResultDto> =>
    ipc.send(FACETS_FILES_COMMANDS.removeFileFromProject, { request }),
  prepareDelete: (
    request: PrepareDeleteRequestDto
  ): Promise<PrepareDeleteResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.prepareDelete, { request }),
  moveNodeToTrash: (
    request: MoveFileNodeToTrashRequestDto
  ): Promise<FileTreeMutationResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.moveNodeToTrash, { request }),
  materializeFile: (
    request: FilesMaterializeRequestDto
  ): Promise<FilesMaterializeResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.materializeFile, { request }),
  previewDecision: (request: FilesPreviewDecisionRequestDto): Promise<FilesPreviewDecisionResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.previewDecision, { request }),
  openExternally: (request: FilesOpenExternallyRequestDto): Promise<FilesOpenExternallyResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.openExternally, { request }),
  exportFile: (request: FilesExportRequestDto): Promise<FilesExportResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.exportFile, { request }),
  deleteFile: (request: FilesDeleteRequestDto): Promise<FilesDeleteResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.deleteFilePermanently, { request }),
  withdrawUpload: (request: FilesDeleteRequestDto): Promise<FilesActionResultDto> =>
    ipc.send(FACETS_FILES_COMMANDS.withdrawUpload, { request }),
  createShareLink: (request: CreateFileShareLinkRequestDto): Promise<FileShareLinkUrlResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.createShareLink, { request }),
  shareLinks: (request: FileShareLinksRequestDto): Promise<FileShareLinksResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.shareLinks, { request }),
  copyShareLink: (request: FileShareLinkRequestDto): Promise<FileShareLinkUrlResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.copyShareLink, { request }),
  revokeShareLink: (request: FileShareLinkRequestDto): Promise<FileShareLinkRevokeResponseDto> =>
    ipc.send(FACETS_FILES_COMMANDS.revokeShareLink, { request })
});
