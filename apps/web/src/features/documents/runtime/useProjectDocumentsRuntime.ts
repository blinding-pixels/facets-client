import {
  currentDateTimeDisplay,
  displayTimeZone,
  formatDateTimeInDisplay,
  type DateTimeDisplay,
} from "../../../domains/date-time";
import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { QueryProjectDocumentsResponseDto } from "@facets/contracts";
import { documentsQueryKeys } from "./queryKeys";
import { usePlatform } from "../../../platform/context";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { awaitHostQueryReread } from "../../../platform/runtime/hostQueryReread";
import type { ProjectDocumentsRuntime, ProjectDocumentsSurfaceTarget } from "../types";

interface UseProjectDocumentsRuntimeOptions {
  target: ProjectDocumentsSurfaceTarget | null;
  selectedDocumentId?: string | null;
  onSelectDocument?: (documentId: string) => void;
}

export const useProjectDocumentsRuntime = ({
  target,
  selectedDocumentId = null,
  onSelectDocument,
}: UseProjectDocumentsRuntimeOptions): ProjectDocumentsRuntime => {
  const { documentsAdapter: adapter } = usePlatform();
  const queryClient = useQueryClient();
  const [activeDocumentId, setActiveDocumentId] = useState<string | null>(null);
  const [hostConfirmedNewDocumentIds, setHostConfirmedNewDocumentIds] =
    useState<Set<string>>(new Set());
  const [selectionStatus, setSelectionStatus] = useState<string | null>(null);
  const [lastDeletedDocumentId, setLastDeletedDocumentId] = useState<string | null>(null);
  const [deletingDocumentIds, setDeletingDocumentIds] = useState<Set<string>>(new Set());
  const onSelectDocumentRef = useRef(onSelectDocument);
  const targetKey = getDocumentTargetKey(target);
  const activeDocumentIdRef = useRef(activeDocumentId);
  const targetKeyRef = useRef(targetKey);
  const queryKey = target
    ? documentsQueryKeys.list(target.spaceId, target.sourceProjectId)
    : (["documents-inactive"] as const);
  const dateTimeDisplay = currentDateTimeDisplay();
  const timeZone = displayTimeZone();
  const selectDocumentsWithLabels = useMemo(
    () => (response: QueryProjectDocumentsResponseDto) =>
      selectProjectDocumentsWithLabels(response, { ...dateTimeDisplay, timeZone }),
    [dateTimeDisplay, timeZone],
  );
  const listQuery = useQuery({
    enabled: target !== null,
    queryFn: () => {
      if (!target) {
        throw new Error("The Project documents surface is unavailable.");
      }
      return adapter.listProjectDocuments({
        spaceId: target.spaceId,
        sourceProjectId: target.sourceProjectId,
      });
    },
    queryKey,
    select: selectDocumentsWithLabels,
  });
  const createMutation = useMutation({
    mutationFn: () => {
      if (!target) {
        throw new Error("The Project documents surface is unavailable.");
      }
      return adapter.createProjectDocument({
        spaceId: target.spaceId,
        sourceProjectId: target.sourceProjectId,
      });
    },
  });
  const deleteMutation = useMutation({
    mutationFn: (documentId: string) => {
      if (!target) {
        throw new Error("The Project documents surface is unavailable.");
      }
      return adapter.deleteProjectDocument({
        spaceId: target.spaceId,
        sourceProjectId: target.sourceProjectId,
        documentId,
        clientMutationId: createClientMutationId("documents-delete"),
      });
    },
  });
  const response = listQuery.data;

  useEffect(() => {
    onSelectDocumentRef.current = onSelectDocument;
  }, [onSelectDocument]);

  useEffect(() => {
    activeDocumentIdRef.current = activeDocumentId;
  }, [activeDocumentId]);

  useEffect(() => {
    targetKeyRef.current = targetKey;
  }, [targetKey]);

  useEffect(() => {
    setActiveDocumentId(null);
    setHostConfirmedNewDocumentIds(new Set());
    setSelectionStatus(null);
    setLastDeletedDocumentId(null);
    setDeletingDocumentIds(new Set());
  }, [targetKey]);

  useEffect(() => {
    if (!target || !response || response.unavailableReason) {
      return;
    }
    const requested = selectedDocumentId?.trim() ? selectedDocumentId : null;
    const requestedDocument = requested
      ? response.documents.find((document) => document.documentId === requested) ?? null
      : null;
    const nextActive = requestedDocument
      ? requestedDocument.arriving ? null : requestedDocument.documentId
      : requested
        ? null
        : response.documents.find((document) => document.documentId === response.activeDocumentId)
          ?.documentId ?? response.documents.find((document) => !document.arriving)?.documentId ?? null;
    setActiveDocumentId((current) => current === nextActive ? current : nextActive);
    const missingMessage =
      "The requested document is missing or inaccessible. Select another document from the list.";
    setSelectionStatus((current) => requested && !requestedDocument
      ? missingMessage
      : current === missingMessage
        ? null
        : current);
  }, [response, selectedDocumentId, target]);

  const documentItems = useMemo<ProjectDocumentsRuntime["documentItems"]>(
    () => (response?.documents ?? []).map((document, index) => ({
      documentId: document.documentId,
      label: `${target?.projectName ?? "Project"} document ${index + 1}`,
      selected: document.documentId === activeDocumentId,
      updatedAtLabel: document.updatedAtLabel,
      streamId: document.streamId,
      acceptedEpoch: document.acceptedEpoch,
      grantEpoch: document.grantEpoch,
      isDeleting: deletingDocumentIds.has(document.documentId),
      arriving: document.arriving,
    })),
    [activeDocumentId, deletingDocumentIds, response?.documents, target?.projectName],
  );

  const createDocument = () => {
    if (!target || createMutation.isPending) {
      return;
    }
    const mutationTargetKey = targetKey;
    void createMutation.mutateAsync()
      .then(async (created) => {
        if (targetKeyRef.current !== mutationTargetKey) {
          return;
        }
        const document = created.document;
        if (!document) {
          setSelectionStatus("Facets could not create a new document.");
          return;
        }
        setHostConfirmedNewDocumentIds((current) => {
          const next = new Set(current);
          next.add(document.documentId);
          return next;
        });
        const listReread = await awaitHostQueryReread(queryClient, { exact: true, queryKey });
        if (targetKeyRef.current !== mutationTargetKey) {
          return;
        }
        if (!listReread) {
          setSelectionStatus(
            `Document created. ${documentListRereadFailure}`,
          );
          return;
        }
        setActiveDocumentId(document.documentId);
        setSelectionStatus(null);
        onSelectDocumentRef.current?.(document.documentId);
      })
      .catch(() => {
        if (targetKeyRef.current === mutationTargetKey) {
          setSelectionStatus("Facets could not create a new document.");
        }
      });
  };

  const deleteDocument = (documentId: string) => {
    if (!target || deletingDocumentIds.has(documentId)) {
      return;
    }
    const mutationTargetKey = targetKey;
    setDeletingDocumentIds((current) => new Set(current).add(documentId));
    setSelectionStatus(null);
    void deleteMutation.mutateAsync(documentId)
      .then(async (deleted) => {
        if (targetKeyRef.current !== mutationTargetKey) {
          return;
        }
        if (deleted.status !== "applied") {
          setSelectionStatus("Facets could not delete that document.");
          return;
        }
        const current = queryClient.getQueryData<QueryProjectDocumentsResponseDto>(queryKey);
        const remaining = (current?.documents ?? []).filter(
          (document) => document.documentId !== documentId,
        );
        const activeDocumentId = activeDocumentIdRef.current;
        const nextActive = activeDocumentId === documentId
          ? remaining.find((document) => !document.arriving)?.documentId ?? null
          : activeDocumentId;
        setActiveDocumentId(nextActive);
        if (nextActive) {
          onSelectDocumentRef.current?.(nextActive);
        }
        setLastDeletedDocumentId(documentId);
        setHostConfirmedNewDocumentIds((current) => {
          const next = new Set(current);
          next.delete(documentId);
          return next;
        });
        const listReread = await awaitHostQueryReread(queryClient, { exact: true, queryKey });
        if (targetKeyRef.current !== mutationTargetKey) {
          return;
        }
        setSelectionStatus(
          listReread ? "Document deleted." : `Document deleted. ${documentListRereadFailure}`,
        );
      })
      .catch(() => {
        if (targetKeyRef.current === mutationTargetKey) {
          setSelectionStatus("Facets could not delete that document.");
        }
      })
      .finally(() => setDeletingDocumentIds((current) => {
        const next = new Set(current);
        next.delete(documentId);
        return next;
      }));
  };

  const selectedDocument = documentItems.find(
    (document) => document.documentId === activeDocumentId,
  ) ?? null;
  const unavailable =
    !target || (listQuery.isError && response === undefined) || response?.unavailableReason;
  const unavailableReason = response?.unavailableReason === "documents-not-yet-available"
    ? "Documents are not yet available."
    : "The Project documents surface is unavailable.";

  return {
    status: unavailable ? "unavailable" : listQuery.isPending ? "loading" : "ready",
    heading: target?.heading ?? "Project Documents",
    unavailableReason: unavailable ? unavailableReason : null,
    selectionStatus,
    activeDocumentId,
    activeDocumentTarget: activeDocumentId && target
      ? {
          workspaceId: target.workspaceId,
          scope: {
            spaceId: target.spaceId,
            sourceProjectId: target.sourceProjectId,
            documentId: activeDocumentId,
            streamId: selectedDocument?.streamId ?? undefined,
            acceptedEpoch: selectedDocument?.acceptedEpoch ?? undefined,
            grantEpoch: selectedDocument?.grantEpoch ?? undefined,
          },
          heading: selectedDocument?.label ?? "Document",
          projectName: target.projectName,
          parentSpaceName: target.parentSpaceName,
          initialContentState: hostConfirmedNewDocumentIds.has(activeDocumentId)
            ? "host-confirmed-new-empty"
            : undefined,
        }
      : null,
    documentItems,
    isCreatingDocument: createMutation.isPending,
    lastDeletedDocumentId,
    createDocument,
    deleteDocument,
    selectDocument: (documentId) => {
      if (documentItems.some((document) => document.documentId === documentId && document.arriving)) {
        return;
      }
      setActiveDocumentId(documentId);
      setSelectionStatus(null);
      onSelectDocumentRef.current?.(documentId);
    },
  };
};

const documentListRereadFailure =
  "Facets could not reload the document list, so it may be out of date.";

const getDocumentTargetKey = (target: ProjectDocumentsSurfaceTarget | null): string | null =>
  target ? `${target.workspaceId}:${target.spaceId}:${target.sourceProjectId}` : null;

const selectProjectDocumentsWithLabels = (
  response: QueryProjectDocumentsResponseDto,
  dateTimeDisplay: DateTimeDisplay,
) => ({
  ...response,
  documents: response.documents.map(({ updatedAt, ...document }) => ({
    ...document,
    updatedAtLabel: formatUpdatedAt(updatedAt, dateTimeDisplay),
  })),
});

const formatUpdatedAt = (value: string | null, dateTimeDisplay: DateTimeDisplay): string | null => {
  if (!value) return null;
  const parsed = new Date(value);
  return Number.isFinite(parsed.getTime())
    ? formatDateTimeInDisplay(dateTimeDisplay, parsed, {
        month: "short",
        day: "numeric",
        hour: "numeric",
        minute: "2-digit",
      })
    : null;
};
