import { filesUnavailableMeaning } from "../../../platform/failures";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import { useQuery } from "@tanstack/react-query";
import type { FileShareLinkDto } from "@facets/contracts";
import { filesQueryKeys } from "./queryKeys";
import { usePlatform } from "../../../platform/context";
import type {
  ProjectFilePreviewState,
  ProjectFileUploadAnnouncement,
  ProjectFilesRuntime,
  ProjectFilesSurfaceTarget
} from "../types";
import {
  defaultPreviewState,
  formatUploadAnnouncement,
  getTargetKey,
  reconcileUploadAnnouncement,
  toProjectFileItem
} from "./filePresentation";
import { normalizeFilesScope } from "./filesScope";
import { useProjectFilesActions } from "./useProjectFilesActions";

interface UseProjectFilesRuntimeOptions {
  shown: boolean;
  target: ProjectFilesSurfaceTarget | null;
  selectedFileId?: string | null;
  onSelectFile?: (fileId: string | null) => void;
}

export const useProjectFilesRuntime = ({
  shown,
  target,
  selectedFileId = null,
  onSelectFile
}: UseProjectFilesRuntimeOptions): ProjectFilesRuntime => {
  const { filesAdapter } = usePlatform();
  const normalizedTarget = useMemo(() => normalizeFilesScope(target), [target]);
  const normalizedTargetKey = normalizedTarget ? getTargetKey(normalizedTarget) : null;
  const mountedRef = useRef(true);
  const targetKeyRef = useRef<string | null>(normalizedTargetKey);
  const onSelectFileRef = useRef(onSelectFile);
  const filesAdapterRef = useRef(filesAdapter);
  const preferredSelectionRef = useRef<string | null | undefined>(undefined);
  const selectedFileIdRef = useRef<string | null | undefined>(selectedFileId);
  const [selectedInternalFileId, setSelectedInternalFileId] = useState<string | null>(null);
  const [deleteConfirmation, setDeleteConfirmation] =
    useState<ProjectFilesRuntime["deleteConfirmation"]>(null);
  const [actionStatusText, setActionStatusText] = useState<string | null>(null);
  const [uploadAnnouncement, setUploadAnnouncement] =
    useState<ProjectFileUploadAnnouncement | null>(null);
  const setActionStatus = useCallback<Dispatch<SetStateAction<string | null>>>(
    (next) => {
      setUploadAnnouncement(null);
      setActionStatusText(next);
    },
    [],
  );
  const listQueryKey = normalizedTarget
    ? filesQueryKeys.list(
        normalizedTarget.scope ?? "project",
        normalizedTarget.spaceId,
        normalizedTarget.sourceProjectId,
      )
    : (["files-inactive"] as const);
  const filesQuery = useQuery({
    enabled: shown && normalizedTarget !== null,
    queryFn: () => {
      if (!normalizedTarget) {
        throw new Error("The Project Files surface is unavailable.");
      }
      return (normalizedTarget.scope ?? "project") === "project"
        && normalizedTarget.sourceProjectId
        ? filesAdapter.queryProjectFiles({
            spaceId: normalizedTarget.spaceId,
            sourceProjectId: normalizedTarget.sourceProjectId,
          })
        : filesAdapter.querySpaceFiles({
            spaceId: normalizedTarget.spaceId,
          });
    },
    queryKey: listQueryKey,
  });
  const refetchFiles = filesQuery.refetch;
  const manifests = useMemo(
    () => filesQuery.data?.unavailableReason ? [] : filesQuery.data?.files ?? [],
    [filesQuery.data],
  );
  const files = useMemo(
    () => manifests.map((file) => toProjectFileItem(file, selectedInternalFileId)),
    [manifests, selectedInternalFileId],
  );

  useEffect(() => {
    setUploadAnnouncement((current) =>
      reconcileUploadAnnouncement(current, normalizedTargetKey, manifests)
    );
  }, [manifests, normalizedTargetKey]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    onSelectFileRef.current = onSelectFile;
  }, [onSelectFile]);

  useEffect(() => {
    if (filesAdapterRef.current === filesAdapter) return;
    filesAdapterRef.current = filesAdapter;
    if (normalizedTarget) {
      void Promise.allSettled([refetchFiles()]);
    }
  }, [filesAdapter, normalizedTarget, refetchFiles]);

  useEffect(() => {
    targetKeyRef.current = normalizedTargetKey;
    preferredSelectionRef.current = undefined;
    setSelectedInternalFileId(null);
    setDeleteConfirmation(null);
    setUploadAnnouncement(null);
    setActionStatusText(null);
  }, [normalizedTargetKey]);

  useEffect(() => {
    if (!filesQuery.data || filesQuery.data.unavailableReason) {
      return;
    }
    const preferredFileId = preferredSelectionRef.current;
    if (preferredFileId !== undefined) {
      const preferredExists = preferredFileId
        ? manifests.some((file) => file.fileId === preferredFileId)
        : true;
      if (!preferredExists) return;
      preferredSelectionRef.current = undefined;
      selectedFileIdRef.current = selectedFileId;
      setSelectedInternalFileId(preferredFileId);
      return;
    }
    const requestedFileId = selectedFileId?.trim() || null;
    const previousRequestedFileId = selectedFileIdRef.current?.trim() || null;
    selectedFileIdRef.current = selectedFileId;
    const routeSelectionCleared = Boolean(previousRequestedFileId && !requestedFileId);
    const hasRequestedFile = requestedFileId
      ? manifests.some((file) => file.fileId === requestedFileId)
      : false;
    const hasCurrentFile = selectedInternalFileId
      ? manifests.some((file) => file.fileId === selectedInternalFileId)
      : false;
    const nextSelectedFileId = hasRequestedFile
      ? requestedFileId
      : requestedFileId
        ? null
        : hasCurrentFile && !routeSelectionCleared
          ? selectedInternalFileId
          : manifests[0]?.fileId ?? null;
    setSelectedInternalFileId(nextSelectedFileId);
    const missingMessage = "The requested file is missing or inaccessible. Select another file from the list.";
    if (requestedFileId && !hasRequestedFile) {
      setUploadAnnouncement(null);
    }
    setActionStatusText((current) =>
      requestedFileId && !hasRequestedFile
        ? missingMessage
        : current === missingMessage
          ? null
          : current
    );
  }, [filesQuery.data, manifests, selectedFileId, selectedInternalFileId]);

  const setSelectedFile = useCallback((fileId: string | null) => {
    preferredSelectionRef.current = fileId;
    setSelectedInternalFileId(fileId);
    setDeleteConfirmation(null);
    onSelectFileRef.current?.(fileId);
  }, []);

  const selectedFile = useMemo(
    () => files.find((file) => file.fileId === selectedInternalFileId) ?? null,
    [files, selectedInternalFileId]
  );
  const previewQuery = useQuery({
    enabled: Boolean(normalizedTarget && selectedFile),
    queryFn: () => {
      if (!normalizedTarget || !selectedInternalFileId) {
        throw new Error("Preview actions are unavailable for the selected file.");
      }
      return filesAdapter.previewDecision({
        fileId: selectedInternalFileId,
        spaceId: normalizedTarget.spaceId,
        sourceProjectId: normalizedTarget.sourceProjectId,
      });
    },
    queryKey: normalizedTarget && selectedInternalFileId
      ? filesQueryKeys.previewDecision(
          normalizedTarget.spaceId,
          normalizedTarget.sourceProjectId,
          selectedInternalFileId,
        )
      : (["file-preview-inactive"] as const),
  });
  const preview = useMemo<ProjectFilePreviewState>(() => {
    if (!normalizedTarget || !selectedInternalFileId) return defaultPreviewState;
    if (previewQuery.isPending) return { ...defaultPreviewState, status: "loading" };
    if ((previewQuery.isError && previewQuery.data === undefined) || previewQuery.data?.unavailableReason) {
      return {
        ...defaultPreviewState,
        status: "unavailable",
        unavailableReason: previewQuery.data?.unavailableReason
          ? filesUnavailableMeaning(previewQuery.data.unavailableReason).words
          : previewQuery.error instanceof Error
            ? previewQuery.error.message
            : "Preview actions are unavailable for the selected file.",
      };
    }
    return {
      status: "ready",
      previewDisposition: previewQuery.data.previewDisposition,
      openExternallyAllowed: previewQuery.data.openExternallyAllowed,
      exportAllowed: previewQuery.data.exportAllowed,
      quarantineRequired: previewQuery.data.quarantineRequired,
      unavailableReason: null,
    };
  }, [normalizedTarget, previewQuery.data, previewQuery.error, previewQuery.isError, previewQuery.isPending, selectedInternalFileId]);

  const actions = useProjectFilesActions({
    filesAdapter,
    target: normalizedTarget,
    mountedRef,
    targetKeyRef,
    listQueryKey,
    files,
    selectedFileId: selectedInternalFileId,
    selectedFile,
    setSelectedFile,
    setActionStatus,
    setUploadAnnouncement,
    setDeleteConfirmation,
  });
  const unavailableReason = filesQuery.data?.unavailableReason
    ? filesUnavailableMeaning(filesQuery.data.unavailableReason).words
    : (filesQuery.isError && filesQuery.data === undefined) || !normalizedTarget
      ? "The Project Files surface is unavailable."
      : null;
  const actionStatus = uploadAnnouncement
    ? formatUploadAnnouncement(uploadAnnouncement)
    : actionStatusText;

  const rememberedShareLinks = useRef(new Map<string, FileShareLinkDto[]>());
  return {
    status: unavailableReason ? "unavailable" : filesQuery.isPending ? "loading" : "ready",
    heading: normalizedTarget?.heading ?? "Project Files",
    shareContext: normalizedTarget
      ? {
          spaceId: normalizedTarget.spaceId,
          ownsSpace: normalizedTarget.ownsSpace,
          billingFrozen: normalizedTarget.billingFrozen ?? false,
          rememberedLinks: rememberedShareLinks.current
        }
      : null,
    unavailableReason,
    files,
    selectedFileId: selectedInternalFileId,
    selectedFile,
    preview,
    deleteConfirmation,
    scope: normalizedTarget?.scope ?? "project",
    actionStatus,
    selectFile: (fileId) => {
      setActionStatus(null);
      setSelectedFile(fileId);
    },
    retry: () => {
      void Promise.allSettled([refetchFiles()]);
    },
    ...actions
  };
};
