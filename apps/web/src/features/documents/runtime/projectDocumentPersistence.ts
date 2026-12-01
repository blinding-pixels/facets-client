import type * as Y from "yjs";
import type { DocumentMutationResultDto, ProjectDocumentScopeDto } from "@facets/contracts";
import type { FacetsDocumentsAdapter } from "../../../platform/documents/adapter";
import { createOpaqueYdocPersistence } from "../../../platform/runtime/yjs/opaqueYdocPersistence";
import { fileEmbedsSettled } from "./fileEmbeds";

export const createProjectDocumentPersistence = ({ adapter, scope, onSaveSuccess, onDenied }: {
  adapter: FacetsDocumentsAdapter;
  scope: ProjectDocumentScopeDto;
  onSaveSuccess: (response: DocumentMutationResultDto, sourceDoc: Y.Doc | null) => void;
  onDenied?: (reason: string) => void;
}) => createOpaqueYdocPersistence({
  adapter: {
    save: (_, request) => adapter.saveDocumentUpdate({ ...scope, ...request }),
    reload: () => adapter.getProjectDocument({ ...scope, knownVersion: null })
  },
  scope,
  spaceId: scope.spaceId,
  documentId: scope.documentId,
  saveMutationIdPrefix: "documents-save",
  onSaveSuccess,
  onDenied,
  pendingWorkBeforeClose: () => fileEmbedsSettled(scope.documentId)
});

export type ProjectDocumentPersistence = ReturnType<typeof createProjectDocumentPersistence>;
