import {
  useState,
  type Dispatch,
  type MutableRefObject,
  type SetStateAction,
} from "react";
import { useMutation, useQueryClient, type QueryKey } from "@tanstack/react-query";
import type { FacetsFilesAdapter } from "../../../platform/files";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { awaitHostQueryReread } from "../../../platform/runtime/hostQueryReread";
import { devicePlatform } from "../../../platform/shell";
import type {
  ProjectFileDeleteConfirmation,
  ProjectFileItem,
  ProjectFileUploadAnnouncement,
  ProjectFilesSurfaceTarget,
} from "../types";
import {
  filesActionFailure,
  filesUnavailableMeaning,
  unreasonedFailure,
  type FailureMeaning,
} from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import {
  fileListRereadFailure,
  getTargetKey,
} from "./filePresentation";
import { filesQueryKeys } from "./queryKeys";
import { useGetMoreStorage } from "./useGetMoreStorage";
import { useProjectFileUploadAction } from "./useProjectFileUploadAction";


interface UseProjectFilesActionsOptions {
  filesAdapter: FacetsFilesAdapter;
  target: ProjectFilesSurfaceTarget | null;
  mountedRef: MutableRefObject<boolean>;
  targetKeyRef: MutableRefObject<string | null>;
  listQueryKey: QueryKey;
  files: ProjectFileItem[];
  selectedFileId: string | null;
  selectedFile: ProjectFileItem | null;
  setSelectedFile: (fileId: string | null) => void;
  setActionStatus: Dispatch<SetStateAction<string | null>>;
  setUploadAnnouncement: Dispatch<
    SetStateAction<ProjectFileUploadAnnouncement | null>
  >;
  setDeleteConfirmation: Dispatch<
    SetStateAction<ProjectFileDeleteConfirmation | null>
  >;
}

const isCurrentTarget = (
  mountedRef: MutableRefObject<boolean>,
  targetKeyRef: MutableRefObject<string | null>,
  target: ProjectFilesSurfaceTarget | null,
): boolean =>
  mountedRef.current && targetKeyRef.current === getTargetKey(target);

const withSelectedFile = async (
  target: ProjectFilesSurfaceTarget | null,
  selectedFileId: string | null,
  action: (request: {
    fileId: string;
    spaceId: string;
    sourceProjectId: string | null;
  }) => Promise<void>,
) => {
  if (!target || !selectedFileId) {
    return;
  }

  await action({
    fileId: selectedFileId,
    spaceId: target.spaceId,
    sourceProjectId: target.sourceProjectId,
  });
};

export const useProjectFilesActions = ({
  filesAdapter,
  target,
  mountedRef,
  targetKeyRef,
  listQueryKey,
  files,
  selectedFileId,
  selectedFile,
  setSelectedFile,
  setActionStatus,
  setUploadAnnouncement,
  setDeleteConfirmation,
}: UseProjectFilesActionsOptions) => {
  const queryClient = useQueryClient();
  const report = useFailureReport();
  const getMoreStorage = useGetMoreStorage(
    target,
    files.some((file) => file.uploadWaitsForStorage),
  );
  const reportFailure = (failure: FailureMeaning, retry: () => void) => {
    setActionStatus(report(failure, { retry: { label: "Try again", run: retry } }));
  };
  const hostMutation = useMutation({
    mutationFn: (operation: () => Promise<unknown>) => operation(),
  });
  const runHostMutation = <T,>(operation: () => Promise<T>): Promise<T> =>
    hostMutation.mutateAsync(operation) as Promise<T>;
  const [isMaterializing, setIsMaterializing] = useState(false);
  const [isOpeningExternally, setIsOpeningExternally] = useState(false);
  const [isExporting, setIsExporting] = useState(false);
  const [isDeleting, setIsDeleting] = useState(false);
  const [isPreparingDelete, setIsPreparingDelete] = useState(false);
  const [isAssociatingWithProject, setIsAssociatingWithProject] =
    useState(false);
  const [isRemovingFromProject, setIsRemovingFromProject] = useState(false);
  const [isWithdrawingUpload, setIsWithdrawingUpload] = useState(false);

  const uploadAction = useProjectFileUploadAction({
    filesAdapter,
    target,
    mountedRef,
    targetKeyRef,
    listQueryKey,
    setSelectedFile,
    setActionStatus,
    setUploadAnnouncement,
    getMoreStorage,
  });

  const actions = {
    ...uploadAction,
    getMoreStorage,
    isMaterializing,
    isOpeningExternally,
    isExporting,
    isDeleting,
    isPreparingDelete,
    isAssociatingWithProject,
    isRemovingFromProject,
    isWithdrawingUpload,
    materializeSelectedFile: async () => {
      if (isMaterializing) {
        return;
      }

      setIsMaterializing(true);
      setActionStatus("Downloading the file…");

      try {
        const mutationTarget = target;
        if (!mutationTarget) {
          return;
        }
        await withSelectedFile(mutationTarget, selectedFileId, async (request) => {
          const response = await runHostMutation(() => filesAdapter.materializeFile(request));

          if (!isCurrentTarget(mountedRef, targetKeyRef, mutationTarget)) {
            return;
          }

          if (!response.file) {
            reportFailure(response.unavailableReason ? filesUnavailableMeaning(response.unavailableReason) : unreasonedFailure("Facets couldn't download that file."), () => void actions.materializeSelectedFile());
            return;
          }

          const reread = await awaitHostQueryReread(
            queryClient,
            { exact: true, queryKey: listQueryKey },
            {
              exact: true,
              queryKey: filesQueryKeys.previewDecision(
                mutationTarget.spaceId,
                mutationTarget.sourceProjectId,
                request.fileId,
              ),
            },
          );
          if (!isCurrentTarget(mountedRef, targetKeyRef, mutationTarget)) {
            return;
          }
          const downloaded = `Downloaded ${response.file.displayName} to ${devicePlatform.thisDevice}.`;
          setActionStatus(reread ? downloaded : `${downloaded} ${fileListRereadFailure}`);
        });
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Facets couldn't download that file."), () => void actions.materializeSelectedFile());
        }
      } finally {
        if (mountedRef.current) {
          setIsMaterializing(false);
        }
      }
    },
    openSelectedFileExternally: async () => {
      if (isOpeningExternally) {
        return;
      }

      setIsOpeningExternally(true);
      setActionStatus("Opening selected file externally.");

      try {
        const mutationTarget = target;
        if (!mutationTarget) {
          return;
        }
        await withSelectedFile(mutationTarget, selectedFileId, async (request) => {
          const response = await runHostMutation(() => filesAdapter.openExternally(request));

          if (!isCurrentTarget(mountedRef, targetKeyRef, mutationTarget)) {
            return;
          }

          if (response.status === "applied") {
            setActionStatus(`Opened ${selectedFile?.displayName ?? "selected file"} externally.`);
          } else {
            reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.openSelectedFileExternally());
          }
        });
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("External open is unavailable for the selected file."), () => void actions.openSelectedFileExternally());
        }
      } finally {
        if (mountedRef.current) {
          setIsOpeningExternally(false);
        }
      }
    },
    exportSelectedFile: async () => {
      if (isExporting) {
        return;
      }

      setIsExporting(true);
      setActionStatus("Exporting the file…");

      try {
        const mutationTarget = target;
        if (!mutationTarget) {
          return;
        }
        await withSelectedFile(mutationTarget, selectedFileId, async (request) => {
          const response = await runHostMutation(() => filesAdapter.exportFile(request));

          if (!isCurrentTarget(mountedRef, targetKeyRef, mutationTarget)) {
            return;
          }

          if (response.status === "applied") {
            setActionStatus(`Exported ${selectedFile?.displayName ?? "selected file"}.`);
          } else {
            reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.exportSelectedFile());
          }
        });
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Export is unavailable for the selected file."), () => void actions.exportSelectedFile());
        }
      } finally {
        if (mountedRef.current) {
          setIsExporting(false);
        }
      }
    },
    associateSelectedFileWithProject: async (projectId: string) => {
      const trimmedProjectId = projectId.trim();
      if (
        isAssociatingWithProject ||
        !target ||
        !selectedFileId ||
        !selectedFile?.permittedActions.includes("add-to-project") ||
        !trimmedProjectId
      ) {
        return;
      }

      setIsAssociatingWithProject(true);
      setActionStatus(
        `Associating ${selectedFile?.displayName ?? "selected file"} with a Project.`,
      );

      try {
        const response = await runHostMutation(() => filesAdapter.associateFileWithProject({
          spaceId: target.spaceId,
          fileId: selectedFileId,
          projectId: trimmedProjectId,
          clientMutationId: createClientMutationId("files-associate-project"),
        }));

        if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
          return;
        }

        if (response.status !== "applied") {
          reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.associateSelectedFileWithProject(trimmedProjectId));
          return;
        }

        setActionStatus(
          `Associated ${selectedFile?.displayName ?? "selected file"} with that Project.`,
        );
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Facets couldn't add the file to that Project."), () => void actions.associateSelectedFileWithProject(trimmedProjectId));
        }
      } finally {
        if (mountedRef.current) {
          setIsAssociatingWithProject(false);
        }
      }
    },
    removeSelectedFileFromProject: async () => {
      if (
        isRemovingFromProject ||
        !target ||
        (target.scope ?? "project") !== "project" ||
        !target.sourceProjectId ||
        !selectedFileId ||
        !selectedFile?.permittedActions.includes("remove-from-project")
      ) {
        return;
      }

      const removedFile = selectedFile;
      setIsRemovingFromProject(true);
      setActionStatus(
        `Removing ${removedFile?.displayName ?? "selected file"} from this Project.`,
      );

      try {
        const response = await runHostMutation(() => filesAdapter.removeFileFromProject({
          spaceId: target.spaceId,
          fileId: selectedFileId,
          projectId: target.sourceProjectId!,
          clientMutationId: createClientMutationId("files-remove-project"),
        }));

        if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
          return;
        }

        if (response.status !== "applied") {
          reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.removeSelectedFileFromProject());
          return;
        }

        setActionStatus(
          `Removed ${removedFile?.displayName ?? "selected file"} from this Project.`,
        );
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Facets could not remove the file from this Project."), () => void actions.removeSelectedFileFromProject());
        }
      } finally {
        if (mountedRef.current) {
          setIsRemovingFromProject(false);
        }
      }
    },
    prepareDeleteSelectedFile: async () => {
      if (
        isPreparingDelete ||
        !target ||
        !selectedFileId ||
        !selectedFile?.permittedActions.includes("delete-permanently")
      ) {
        return;
      }

      setIsPreparingDelete(true);
      setActionStatus(
        `Preparing delete summary for ${selectedFile.displayName}.`,
      );

      try {
        const response = await runHostMutation(() => filesAdapter.prepareDelete({
          fileId: selectedFileId,
          spaceId: target.spaceId,
          sourceProjectId: target.sourceProjectId,
        }));

        if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
          return;
        }

        if (!response.summary || response.unavailableReason) {
          setDeleteConfirmation(null);
          reportFailure(response.unavailableReason ? filesUnavailableMeaning(response.unavailableReason) : unreasonedFailure("Facets could not prepare the delete confirmation."), () => void actions.prepareDeleteSelectedFile());
          return;
        }

        setDeleteConfirmation({
          fileId: response.summary.fileId,
          displayName: response.summary.displayName,
          otherAssociatedProjects: response.summary.otherAssociatedProjects,
          usedInDocumentTitles: response.summary.usedInDocuments.map(
            (document) => document.title ?? "Untitled document",
          ),
          deleteAllowed: response.summary.deleteAllowed,
        });
        setActionStatus(
          `Review permanent delete summary for ${response.summary.displayName}.`,
        );
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          setDeleteConfirmation(null);
          reportFailure(unreasonedFailure("Facets could not prepare the delete confirmation."), () => void actions.prepareDeleteSelectedFile());
        }
      } finally {
        if (mountedRef.current) {
          setIsPreparingDelete(false);
        }
      }
    },
    cancelDeleteConfirmation: () => {
      setDeleteConfirmation(null);
      setActionStatus(null);
    },
    deleteSelectedFile: async () => {
      if (
        isDeleting ||
        !selectedFile ||
        !selectedFile.permittedActions.includes("delete-permanently")
      ) {
        return;
      }

      const deletedFile = selectedFile;
      setIsDeleting(true);
      setActionStatus(
        `Deleting ${deletedFile.displayName}…`,
      );

      try {
        await withSelectedFile(target, selectedFileId, async (request) => {
          const response = await runHostMutation(() => filesAdapter.deleteFile({
            ...request,
            clientMutationId: createClientMutationId("files-delete-permanent"),
          }));

          if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
            return;
          }

          if (response.status !== "applied") {
            reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.deleteSelectedFile());
            return;
          }

          const currentFiles = files;
          const deletedIndex = currentFiles.findIndex(
            (file) => file.fileId === request.fileId,
          );
          const remaining = currentFiles.filter(
            (file) => file.fileId !== request.fileId,
          );
          const nextIndex =
            deletedIndex >= 0
              ? Math.min(deletedIndex, remaining.length - 1)
              : 0;
          const nextSelectedFileId = remaining[nextIndex]?.fileId ?? null;
          setDeleteConfirmation(null);
          setSelectedFile(nextSelectedFileId);
          const listsReread = await awaitHostQueryReread(queryClient, {
            queryKey: filesQueryKeys.lists,
          });
          if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
            return;
          }
          const deleted = `Deleted ${deletedFile.displayName}.`;
          setActionStatus(listsReread ? deleted : `${deleted} ${fileListRereadFailure}`);
        });
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Delete is unavailable for the selected file."), () => void actions.deleteSelectedFile());
        }
      } finally {
        if (mountedRef.current) {
          setIsDeleting(false);
        }
      }
    },
    withdrawSelectedUpload: async () => {
      if (
        isWithdrawingUpload ||
        !selectedFile ||
        !selectedFile.permittedActions.includes("withdraw-upload")
      ) {
        return;
      }

      const withdrawnFile = selectedFile;
      setIsWithdrawingUpload(true);
      setActionStatus(`Withdrawing the upload of ${withdrawnFile.displayName}.`);

      try {
        await withSelectedFile(target, selectedFileId, async (request) => {
          const response = await runHostMutation(() => filesAdapter.withdrawUpload({
            ...request,
            clientMutationId: createClientMutationId("files-withdraw-upload"),
          }));

          if (!isCurrentTarget(mountedRef, targetKeyRef, target)) {
            return;
          }

          if (response.status !== "applied") {
            reportFailure(filesActionFailure(response.status, response.unavailableReason), () => void actions.withdrawSelectedUpload());
            return;
          }

          setActionStatus(`Withdrew the upload of ${withdrawnFile.displayName}.`);
        });
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Facets could not withdraw the upload."), () => void actions.withdrawSelectedUpload());
        }
      } finally {
        if (mountedRef.current) {
          setIsWithdrawingUpload(false);
        }
      }
    },
  };
  return actions;
};
