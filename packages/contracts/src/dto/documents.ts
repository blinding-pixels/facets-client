import type { ProjectDocumentScopeDto } from "../generated/documents";

export type {
  ActiveProjectDocumentDto,
  CreateProjectDocumentResponseDto,
  DeleteProjectDocumentRequestDto,
  DocumentCommandStatusDto,
  DocumentMutationResultDto,
  DocumentSnapshotEncodingDto,
  ProjectDocumentScopeDto,
  ProjectDocumentSummaryDto,
  QueryProjectDocumentRequestDto,
  QueryProjectDocumentResponseDto,
  QueryProjectDocumentsRequestDto,
  QueryProjectDocumentsResponseDto,
  SaveDocumentUpdateRequestDto,
} from "../generated/documents";

export type {
  DocumentFileStatusDto,
  ExportDocumentBlockDto,
  ExportDocumentRequestDto,
  ExportDocumentResponseDto,
  ExportDocumentRunDto,
  ImportDocumentMarkdownResponseDto,
} from "../generated/command-registry";

export const FACETS_DOCUMENTS_COMMANDS = {
  listProjectDocuments: "facets_documents_list_project_documents",
  createProjectDocument: "facets_documents_create_project_document",
  getProjectDocument: "facets_documents_get_project_document",
  saveDocumentUpdate: "facets_documents_save_document_update",
  deleteProjectDocument: "facets_documents_delete_project_document",
  importMarkdown: "facets_documents_import_markdown_from_native_file",
  exportDocument: "facets_documents_export_to_native_file",
  queryFileEmbeds: "facets_documents_query_file_embeds",
  embedFile: "facets_documents_embed_file",
  embedNativeFiles: "facets_documents_embed_native_files",
} as const;

export const FACETS_DOCUMENTS_EVENTS = {
  filesDropped: "facets://files-dropped",
} as const;

export interface FilesDroppedEventDto {
  dropId: string;
  x: number;
  y: number;
}

export interface ProjectDocumentAuthorityDto {
  streamId: string;
  acceptedEpoch: number;
  grantEpoch: number;
}

export interface ProjectDocumentsSurfaceTargetDto {
  workspaceId: string;
  spaceId: string;
  sourceProjectId: string;
  heading: string;
  projectName: string;
  parentSpaceName: string;
}

export interface ProjectDocumentSurfaceTargetDto {
  workspaceId: string;
  scope: ProjectDocumentScopeDto & Partial<ProjectDocumentAuthorityDto>;
  heading: string;
  projectName: string;
  parentSpaceName: string;
}

export type CreateProjectDocumentRequestDto = import("../generated/documents").QueryProjectDocumentsRequestDto;
