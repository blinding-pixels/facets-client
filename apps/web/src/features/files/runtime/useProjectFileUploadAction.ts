import {
  useState,
  type Dispatch,
  type MutableRefObject,
  type SetStateAction,
} from "react";
import { useMutation, useQueryClient, type QueryKey } from "@tanstack/react-query";
import type {
  RequestProjectFileUploadResponseDto,
} from "@facets/contracts";
import type { FacetsFilesAdapter } from "../../../platform/files";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { awaitHostQueryReread } from "../../../platform/runtime/hostQueryReread";
import type {
  ProjectFilesSurfaceTarget,
  ProjectFileUploadAnnouncement,
} from "../types";
import { filesActionFailure, unreasonedFailure, type FailureMeaning } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import {
  fileListRereadFailure,
  getTargetKey,
} from "./filePresentation";

interface UseProjectFileUploadActionOptions {
  filesAdapter: FacetsFilesAdapter;
  target: ProjectFilesSurfaceTarget | null;
  mountedRef: MutableRefObject<boolean>;
  targetKeyRef: MutableRefObject<string | null>;
  listQueryKey: QueryKey;
  setSelectedFile: (fileId: string | null) => void;
  setActionStatus: Dispatch<SetStateAction<string | null>>;
  setUploadAnnouncement: Dispatch<
    SetStateAction<ProjectFileUploadAnnouncement | null>
  >;
  getMoreStorage: (() => void) | null;
}

export const useProjectFileUploadAction = ({
  filesAdapter,
  target,
  mountedRef,
  targetKeyRef,
  listQueryKey,
  setSelectedFile,
  setActionStatus,
  setUploadAnnouncement,
  getMoreStorage,
}: UseProjectFileUploadActionOptions) => {
  const queryClient = useQueryClient();
  const storageFixes = getMoreStorage
    ? { "buy-storage": { label: "Get more storage", run: getMoreStorage } }
    : {};
  const uploadMutation = useMutation({
    mutationFn: (operation: () => ReturnType<typeof requestFileUpload>) => operation(),
  });
  const [isUploading, setIsUploading] = useState(false);
  const report = useFailureReport();

  const requestUpload = async (): Promise<void> => {
      const reportFailure = (failure: FailureMeaning) => {
        setActionStatus(report(failure, { ...storageFixes, retry: { label: "Try again", run: () => void requestUpload() } }));
      };
      if (!target || isUploading) return;

      setIsUploading(true);
      setActionStatus(
        "Uploading the file…",
      );

      try {
        const response = await uploadMutation.mutateAsync(() =>
          requestFileUpload(
            filesAdapter,
            target.spaceId,
            (target.scope ?? "project") === "project" ? target.sourceProjectId : null,
          ),
        );

        if (!isCurrentTarget(mountedRef, targetKeyRef, target)) return;

        if (response.file) {
          const listReread = await awaitHostQueryReread(queryClient, {
            exact: true,
            queryKey: listQueryKey,
          });
          if (!isCurrentTarget(mountedRef, targetKeyRef, target)) return;
          if (!listReread) {
            setActionStatus(`Added ${response.file.displayName}. ${fileListRereadFailure}`);
            return;
          }
          setSelectedFile(response.file.fileId);
          setActionStatus(null);
          setUploadAnnouncement({
            operation: "upload",
            operationId: response.clientMutationId,
            targetKey: getTargetKey(target)!,
            fileId: response.file.fileId,
            revisionId: response.file.revisionId,
            displayName: response.file.displayName,
            stage: response.file.uploadState,
            uploadStateGeneration: response.file.uploadStateGeneration,
          });
          return;
        }

        if (response.status !== "applied" && response.unavailableReason === "picker-dismissed") {
          setActionStatus(null);
          return;
        }
        if (response.status !== "applied") {
          reportFailure(filesActionFailure(response.status, response.unavailableReason));
          return;
        }

        reportFailure(unreasonedFailure("Facets could not confirm the added file."));
      } catch {
        if (isCurrentTarget(mountedRef, targetKeyRef, target)) {
          reportFailure(unreasonedFailure("Facets could not add the selected file."));
        }
      } finally {
        if (mountedRef.current) setIsUploading(false);
      }
  };

  return {
    isUploading,
    requestUpload,
  };
};

export const requestFileUpload = async (
  filesAdapter: FacetsFilesAdapter,
  spaceId: string,
  sourceProjectId: string | null,
): Promise<RequestProjectFileUploadResponseDto & { clientMutationId: string }> => {
  const clientMutationId = createClientMutationId(sourceProjectId ? "files-project-upload" : "files-space-upload");
  const response = sourceProjectId
    ? await filesAdapter.requestProjectFileUpload({ spaceId, sourceProjectId, clientMutationId })
    : await filesAdapter.requestSpaceFileUpload({ spaceId, clientMutationId });
  return { ...response, clientMutationId: response.clientMutationId ?? clientMutationId };
};

const isCurrentTarget = (
  mountedRef: MutableRefObject<boolean>,
  targetKeyRef: MutableRefObject<string | null>,
  target: ProjectFilesSurfaceTarget,
): boolean => mountedRef.current && targetKeyRef.current === getTargetKey(target);
