import { formatDisplayDateTime } from "../../../domains/date-time";
import type { FilesManifestSummaryDto } from "@facets/contracts";
import { devicePlatform } from "../../../platform/shell";
import type {
  ProjectFileItem,
  ProjectFilePreviewState,
  ProjectFileUploadAnnouncement,
  ProjectFilesSurfaceTarget
} from "../types";

export const formatBytes = (value: number): string => {
  if (!Number.isFinite(value) || value <= 0) {
    return "0 B";
  }

  if (value < 1024) {
    return `${value} B`;
  }

  const units = ["KB", "MB", "GB", "TB"];
  let size = value;
  let unitIndex = -1;

  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024;
    unitIndex += 1;
  }

  const shown = size >= 10 ? String(Math.round(size)) : size.toFixed(1).replace(/\.0$/, "");
  return `${shown} ${units[unitIndex]}`;
};

const formatTimestamp = (value: string): string => {
  const parsed = new Date(value);

  if (Number.isNaN(parsed.getTime())) {
    return "Unknown update time";
  }

  return formatDisplayDateTime(parsed, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit"
  });
};

export const fileListRereadFailure =
  "Facets could not reload the file list, so it may be out of date.";

export const mapMaterializationLabel = (
  state: FilesManifestSummaryDto["materializationState"]
): string => {
  switch (state) {
    case "materialized":
      return `On ${devicePlatform.thisDevice}`;
    case "eviction-pending":
      return `Removing from ${devicePlatform.thisDevice}`;
    case "revoked":
      return "No longer shared";
    case "not-materialized":
    default:
      return `Not on ${devicePlatform.thisDevice}`;
  }
};

export const mapUploadLabel = (
  state: FilesManifestSummaryDto["uploadState"],
  progressPercent: number | null = null
): string => {
  switch (state) {
    case "pending":
      return "Waiting to upload";
    case "uploading":
      return progressPercent === null ? "Uploading" : `Uploading ${progressPercent}%`;
    case "finalizing":
      return "Finishing upload";
    case "retryable":
      return "Upload will retry";
    case "failed-closed":
      return "Upload failed";
    case "durable":
    default:
      return "Uploaded";
  }
};

export const formatUploadAnnouncement = (
  announcement: ProjectFileUploadAnnouncement
): string | null => {
  switch (announcement.stage) {
    case "pending":
      return `Added ${announcement.displayName}. Waiting to upload.`;
    case "uploading":
      return `Uploading ${announcement.displayName}.`;
    case "finalizing":
      return `Finishing upload for ${announcement.displayName}.`;
    case "durable":
      return null;
    case "retryable":
      return `Upload for ${announcement.displayName} will retry.`;
    case "failed-closed":
      return `Upload could not complete for ${announcement.displayName}.`;
  }
};

export const reconcileUploadAnnouncement = (
  current: ProjectFileUploadAnnouncement | null,
  targetKey: string | null,
  manifests: FilesManifestSummaryDto[]
): ProjectFileUploadAnnouncement | null => {
  if (!current) return null;
  if (current.targetKey !== targetKey) return null;

  const manifest = manifests.find(
    (candidate) =>
      candidate.fileId === current.fileId &&
      candidate.revisionId === current.revisionId
  );
  if (!manifest || manifest.uploadStateGeneration === null) {
    return current;
  }
  if (
    current.uploadStateGeneration !== null &&
    manifest.uploadStateGeneration <= current.uploadStateGeneration
  ) {
    return current;
  }

  return {
    ...current,
    displayName: manifest.displayName,
    stage: manifest.uploadState,
    uploadStateGeneration: manifest.uploadStateGeneration
  };
};

export const toProjectFileItem = (
  manifest: FilesManifestSummaryDto,
  selectedFileId: string | null
): ProjectFileItem => ({
  fileId: manifest.fileId,
  displayName: manifest.displayName,
  declaredMediaType: manifest.declaredMediaType,
  extensionHint: manifest.extensionHint,
  plaintextSizeLabel: formatBytes(manifest.plaintextSizeBytes),
  materializationState: manifest.materializationState,
  materializationLabel: manifest.uploadState === "durable" ? mapMaterializationLabel(manifest.materializationState) : null,
  uploadState: manifest.uploadState,
  uploadProgressPercent: manifest.uploadProgressPercent,
  uploadLabel: manifest.uploadWaitsForStorage
    ? "Waiting for storage"
    : mapUploadLabel(manifest.uploadState, manifest.uploadProgressPercent),
  uploadWaitsForStorage: manifest.uploadWaitsForStorage,
  associatedProjectIds: manifest.associatedProjectIds ?? [],
  associatedProjects:
    manifest.associatedProjects ??
    (manifest.associatedProjectIds ?? []).map((projectId) => ({ projectId, name: projectId })),
  permittedActions: manifest.permittedActions ?? [],
  updatedAtLabel: formatTimestamp(manifest.updatedAt),
  selected: manifest.fileId === selectedFileId
});

export const defaultPreviewState: ProjectFilePreviewState = {
  status: "idle",
  previewDisposition: null,
  openExternallyAllowed: false,
  exportAllowed: false,
  quarantineRequired: false,
  unavailableReason: null
};

export const getTargetKey = (target: ProjectFilesSurfaceTarget | null): string | null =>
  target
    ? `${target.spaceId}:${target.scope ?? "project"}:${target.sourceProjectId ?? "space"}`
    : null;
