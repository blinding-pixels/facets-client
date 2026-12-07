import type {
  CreateProjectDocumentRequestDto,
  CreateProjectDocumentResponseDto,
  DeleteProjectDocumentRequestDto,
  DocumentMutationResultDto,
  EmbedFileRequestDto,
  EmbedFileResponseDto,
  EmbedNativeFilesRequestDto,
  EmbedNativeFilesResponseDto,
  ExportDocumentMarkdownRequestDto,
  ExportDocumentMarkdownResponseDto,
  FilesDroppedEventDto,
  ImportDocumentMarkdownResponseDto,
  QueryFileEmbedsRequestDto,
  QueryFileEmbedsResponseDto,
  QueryProjectDocumentRequestDto,
  QueryProjectDocumentResponseDto,
  QueryProjectDocumentsRequestDto,
  QueryProjectDocumentsResponseDto,
  SaveDocumentUpdateRequestDto,
} from "@facets/contracts";
import { FACETS_DOCUMENTS_COMMANDS, FACETS_DOCUMENTS_EVENTS } from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";

export type EmbedPastedFilesRequest = Omit<EmbedNativeFilesRequestDto, "source">;
const PAGE_PASTED_FILE_MAX_BYTES = 64 * 1024 * 1024;

const readBase64 = (file: File): Promise<string> =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });

export interface FacetsDocumentsAdapter {
  listProjectDocuments: (request: QueryProjectDocumentsRequestDto) => Promise<QueryProjectDocumentsResponseDto>;
  createProjectDocument: (request: CreateProjectDocumentRequestDto) => Promise<CreateProjectDocumentResponseDto>;
  getProjectDocument: (request: QueryProjectDocumentRequestDto) => Promise<QueryProjectDocumentResponseDto>;
  saveDocumentUpdate: (request: SaveDocumentUpdateRequestDto) => Promise<DocumentMutationResultDto>;
  deleteProjectDocument: (request: DeleteProjectDocumentRequestDto) => Promise<DocumentMutationResultDto>;
  importMarkdown: () => Promise<ImportDocumentMarkdownResponseDto>;
  exportMarkdown: (request: ExportDocumentMarkdownRequestDto) => Promise<ExportDocumentMarkdownResponseDto>;
  queryFileEmbeds: (request: QueryFileEmbedsRequestDto) => Promise<QueryFileEmbedsResponseDto>;
  embedFile: (request: EmbedFileRequestDto) => Promise<EmbedFileResponseDto>;
  embedNativeFiles: (request: EmbedNativeFilesRequestDto) => Promise<EmbedNativeFilesResponseDto>;
  embedPastedFiles: (request: EmbedPastedFilesRequest, files: readonly File[]) => Promise<EmbedNativeFilesResponseDto>;
  subscribeFilesDropped: (handler: (event: FilesDroppedEventDto) => void) => Promise<() => void>;
}

const embedFilesFromPage = async (ipc: FacetsIpcTransport, request: EmbedPastedFilesRequest, files: readonly File[]): Promise<EmbedNativeFilesResponseDto> => {
  const results: EmbedFileResponseDto[] = [];
  for (const [index, file] of files.entries()) {
    results.push(file.size > PAGE_PASTED_FILE_MAX_BYTES
      ? { embed: null, unavailableReason: "too-large" }
      : await ipc.send(FACETS_DOCUMENTS_COMMANDS.embedFile, { request: {
          ...request,
          clientMutationId: `${request.clientMutationId}-${index}`,
          source: { kind: "pastedFile", fileName: file.name, bytes: await readBase64(file) }
        } }).catch(() => ({ embed: null, unavailableReason: null })));
  }
  return { results };
};

export const createFacetsDocumentsAdapter = (ipc: FacetsIpcTransport, { pastesFromPage = false } = {}): FacetsDocumentsAdapter => ({
  listProjectDocuments: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.listProjectDocuments, { request }),
  createProjectDocument: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.createProjectDocument, { request }),
  getProjectDocument: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.getProjectDocument, { request }),
  saveDocumentUpdate: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.saveDocumentUpdate, { request }),
  deleteProjectDocument: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.deleteProjectDocument, { request }),
  importMarkdown: () => ipc.send(FACETS_DOCUMENTS_COMMANDS.importMarkdown, undefined),
  exportMarkdown: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.exportMarkdown, { request }),
  queryFileEmbeds: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.queryFileEmbeds, { request }),
  embedFile: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.embedFile, { request }),
  embedNativeFiles: (request) => ipc.send(FACETS_DOCUMENTS_COMMANDS.embedNativeFiles, { request }),
  embedPastedFiles: (request, files) => pastesFromPage
    ? embedFilesFromPage(ipc, request, files)
    : ipc.send(FACETS_DOCUMENTS_COMMANDS.embedNativeFiles, { request: { ...request, source: { kind: "clipboard" } } }),
  subscribeFilesDropped: async (handler) => {
    if (!ipc.subscribe) {
      return () => undefined;
    }
    return ipc.subscribe(FACETS_DOCUMENTS_EVENTS.filesDropped, handler);
  },
});
