import type {
  FileShareLinkDto,
  FilesFileActionDto,
  FilesManifestMaterializationStateDto,
  FilesPreviewDispositionDto,
  FilesUploadStateDto
} from "@facets/contracts";

export interface ProjectFilesSurfaceTarget {
  scope?: "space" | "project";
  spaceId: string;
  sourceProjectId: string | null;
  heading: string;
  projectName: string;
  parentSpaceName: string;
  ownsSpace: boolean;
  billingFrozen?: boolean;
}

export interface FileShareContext {
  spaceId: string;
  ownsSpace: boolean;
  billingFrozen: boolean;
  rememberedLinks: Map<string, FileShareLinkDto[]>;
}

export interface ProjectFileItem {
  fileId: string;
  displayName: string;
  declaredMediaType: string | null;
  extensionHint: string | null;
  plaintextSizeLabel: string;
  materializationState: FilesManifestMaterializationStateDto;
  materializationLabel: string | null;
  uploadState: FilesUploadStateDto;
  uploadProgressPercent: number | null;
  uploadLabel: string;
  uploadWaitsForStorage: boolean;
  associatedProjectIds: string[];
  associatedProjects: ProjectFileAssociatedProject[];
  permittedActions: FilesFileActionDto[];
  updatedAtLabel: string;
  selected: boolean;
}

export interface ProjectFileAssociatedProject {
  projectId: string;
  name: string;
}

export interface ProjectFilePreviewState {
  status: "idle" | "loading" | "ready" | "unavailable";
  previewDisposition: FilesPreviewDispositionDto | null;
  openExternallyAllowed: boolean;
  exportAllowed: boolean;
  quarantineRequired: boolean;
  unavailableReason: string | null;
}

export interface ProjectFileDeleteConfirmation {
  fileId: string;
  displayName: string;
  otherAssociatedProjects: Array<{
    projectId: string;
    name: string;
  }>;
  usedInDocumentTitles: string[];
  deleteAllowed: boolean;
}

export interface ProjectFileUploadAnnouncement {
  operation: "upload";
  operationId: string;
  targetKey: string;
  fileId: string;
  revisionId: string;
  displayName: string;
  stage: FilesUploadStateDto;
  uploadStateGeneration: number | null;
}

export interface ProjectFilesRuntime {
  status: "loading" | "ready" | "unavailable";
  shareContext: FileShareContext | null;
  heading: string;
  unavailableReason: string | null;
  files: ProjectFileItem[];
  selectedFileId: string | null;
  selectedFile: ProjectFileItem | null;
  preview: ProjectFilePreviewState;
  deleteConfirmation: ProjectFileDeleteConfirmation | null;
  isUploading: boolean;
  isMaterializing: boolean;
  isOpeningExternally: boolean;
  isExporting: boolean;
  isDeleting: boolean;
  isPreparingDelete: boolean;
  isAssociatingWithProject: boolean;
  isRemovingFromProject: boolean;
  isWithdrawingUpload: boolean;
  actionStatus: string | null;
  scope: "space" | "project";
  selectFile: (fileId: string | null) => void;
  requestUpload: () => Promise<void>;
  materializeSelectedFile: () => Promise<void>;
  openSelectedFileExternally: () => Promise<void>;
  exportSelectedFile: () => Promise<void>;
  associateSelectedFileWithProject: (projectId: string) => Promise<void>;
  removeSelectedFileFromProject: () => Promise<void>;
  prepareDeleteSelectedFile: () => Promise<void>;
  cancelDeleteConfirmation: () => void;
  deleteSelectedFile: () => Promise<void>;
  withdrawSelectedUpload: () => Promise<void>;
  getMoreStorage: (() => void) | null;
  retry: () => void;
}
