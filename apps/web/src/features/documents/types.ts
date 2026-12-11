import type { FileEmbedDto } from "@facets/contracts";
import type { DocumentSaveStatusMessages } from "./runtime/documentSaveStatusMessage";
import type {
  ProjectDocumentSurfaceTargetDto,
  ProjectDocumentsSurfaceTargetDto,
} from "@facets/contracts";
import type {
  DocumentBlock,
  DocumentCommentAnchor,
  DocumentCommentFilter,
  DocumentCommentRecord,
} from "../../domains/document";
import type {
  DocumentFormattingCommandId,
  DocumentFormattingState,
} from "./runtime/formatting";
import type { DocumentFileFormat } from "../../platform/failures";

export type {
  DocumentFormattingCommandId,
  DocumentFormattingState,
} from "./runtime/formatting";

export type ProjectDocumentsSurfaceTarget = ProjectDocumentsSurfaceTargetDto;
export type ProjectDocumentSurfaceTarget = ProjectDocumentSurfaceTargetDto & {
  initialContentState?: "host-confirmed-new-empty";
};

export type { DocumentFileFormat };

export interface DocumentExportImagesPrompt {
  format: DocumentFileFormat;
  count: number;
  downloadFailed: boolean;
}

export type DocumentExportImagesAnswer = "download" | "continue" | "cancel";

export interface RemovedFileEmbed {
  fileId: string;
  displayName: string;
  usedElsewhere: string[];
}

export interface DocumentEditorController {
  focusDocumentStart: () => void;
}

export interface DocumentCommentViewModel extends DocumentCommentRecord {
  anchorResolution: "resolved" | "unresolved";
}

export interface DocumentLinkEditorState {
  error: string | null;
  href: string;
  open: boolean;
  selectedText: string;
}

export interface ProjectDocumentRuntime {
  viewedEmbed: FileEmbedDto | null;
  removedEmbed: RemovedFileEmbed | null;
  keepRemovedEmbedInFiles: () => void;
  deleteRemovedEmbed: () => void;
  closeEmbedViewer: () => void;
  openViewedEmbedInDefaultApp: () => void;
  saveStatusMessages: DocumentSaveStatusMessages;
  characterLimitStatus: string | null;
  status: "loading" | "ready" | "unavailable";
  documentId: string;
  heading: string;
  updatedAtLabel: string | null;
  unavailableReason: string | null;
  blocks: DocumentBlock[];
  commentFilter: DocumentCommentFilter;
  comments: DocumentCommentViewModel[];
  totalComments: number;
  openComments: number;
  resolvedComments: number;
  commentDraft: string;
  composerOpen: boolean;
  selectionAnchor: DocumentCommentAnchor | null;
  selectionAnchorLabel: string;
  canAddComment: boolean;
  fileBusy: boolean;
  fileStatus: string | null;
  formattingState: DocumentFormattingState;
  formattingStatus: string | null;
  linkEditor: DocumentLinkEditorState;
  bindEditorElement: (element: HTMLElement | null) => void;
  applyLink: () => void;
  cancelLinkEditing: () => void;
  importMarkdown: () => void;
  exportDocument: (format: DocumentFileFormat) => void;
  exportImagesPrompt: DocumentExportImagesPrompt | null;
  answerExportImagesPrompt: (answer: DocumentExportImagesAnswer) => void;
  runFormattingCommand: (commandId: DocumentFormattingCommandId) => void;
  setLinkHref: (value: string) => void;
  focusCommentAnchor: (commentId: string) => void;
  recoverCommentAnchor: (commentId: string) => void;
  setCommentDraft: (value: string) => void;
  setCommentFilter: (filter: DocumentCommentFilter) => void;
  openCommentComposer: () => void;
  closeCommentComposer: () => void;
  submitComment: () => void;
  toggleCommentStatus: (commentId: string) => void;
}

export interface ProjectDocumentsSurfaceItem {
  documentId: string;
  label: string;
  selected: boolean;
  updatedAtLabel: string | null;
  streamId: string | null;
  acceptedEpoch: number | null;
  grantEpoch: number | null;
  isDeleting: boolean;
  arriving: boolean;
}

export interface ProjectDocumentsRuntime {
  status: "loading" | "ready" | "unavailable";
  heading: string;
  unavailableReason: string | null;
  selectionStatus: string | null;
  activeDocumentId: string | null;
  activeDocumentTarget: ProjectDocumentSurfaceTarget | null;
  documentItems: ProjectDocumentsSurfaceItem[];
  isCreatingDocument: boolean;
  lastDeletedDocumentId: string | null;
  createDocument: () => void;
  deleteDocument: (documentId: string) => void;
  selectDocument: (documentId: string) => void;
}
