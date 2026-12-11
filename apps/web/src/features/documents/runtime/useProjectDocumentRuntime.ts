import { formatDisplayDateTime } from "../../../domains/date-time";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import type { ExportDocumentResponseDto, FileEmbedDto } from "@facets/contracts";
import { fileEmbedUrl, fileEmbedsSettled, type DocumentFileEmbedsBinding } from "./fileEmbeds";
import { documentExportBlocks, mountDocumentPrint } from "./documentExport";
import {
  documentFileFailure,
  type DocumentFileFormat,
  filesUnavailableMeaning,
  isSpaceRefusalReason,
  spaceRefusalFailure,
  unreasonedFailure,
  type FailureMeaning,
} from "../../../platform/failures";
import { markdownSideFileHref, sanitizeMarkdownExportComponent } from "./markdown";
import * as Y from "yjs";
import {
  addDocumentComment,
  projectDocument,
  readDocument,
  replaceDocument,
  selectDocumentCommentsByFilter,
  setDocumentCommentStatus,
  type DocumentCommentAnchor,
  type DocumentCommentFilter,
} from "../../../domains/document";
import { useLiveAnnouncer } from "../../../ui/LiveAnnouncer";
import { useFailureReport, type FailureFixActions } from "../../../ui/error-slip";
import { usePlatform } from "../../../platform/context";
import {
  DOCUMENT_COLLECTIONS,
} from "@facets/contracts";
import type { FacetsDocumentsAdapter } from "../../../platform/documents/adapter";
import { documentsQueryKeys } from "./queryKeys";
import type {
  DocumentCommentViewModel,
  DocumentExportImagesAnswer,
  DocumentExportImagesPrompt,
  DocumentLinkEditorState,
  ProjectDocumentRuntime,
  ProjectDocumentSurfaceTarget,
  RemovedFileEmbed,
} from "../types";
import {
  mountDocumentEditor,
  type DocumentCommentAnchorResolution,
  type DocumentEditorRuntimeController,
} from "./prosemirror";
import type { DocumentCharacterFill } from "./documentCharacterLimit";
import { createDocumentSaveStatusMessages } from "./documentSaveStatusMessage";
import {
  createUnavailableDocumentFormattingState,
  documentFormattingStatesEqual,
  type DocumentFormattingCommandId,
  type DocumentFormattingState,
  type DocumentLinkRequest,
} from "./formatting";
import {
  changedTypesIncludeProjectionOwner,
  createDocumentProjectionSyncScheduler,
} from "./documentProjectionSync";
import { createProjectDocumentPersistence } from "./projectDocumentPersistence";
import { PROVIDER_ORIGIN } from "../../../platform/runtime/yjs/opaqueYdocPersistence";

interface UseProjectDocumentRuntimeOptions {
  target: ProjectDocumentSurfaceTarget | null;
  shown: boolean;
  readOnly: boolean;
  hostGeneration?: number;
  hostRetractedAt?: number;
}

const DOCUMENT_AUTHORITATIVE_REFRESH_ORIGIN = PROVIDER_ORIGIN;
const DOCUMENT_AUTHORITATIVE_REFRESH_DEBOUNCE_MS = 75;

export const documentArrivingMessage = "This document is still arriving.";
export const documentAdditionTooLargeMessage = "That's too large to add to this document.";

const documentCharacterFillMessages: Record<DocumentCharacterFill, string | null> = {
  room: null,
  "almost-full": "This document is almost full.",
  full: "This document is full. Delete some text to add more.",
};

const describeDocumentHostRefusal = (reason: string | null): string =>
  isSpaceRefusalReason(reason) ? spaceRefusalFailure(reason).words : "The selected document is unavailable.";

export const documentTransactionNeedsReactProjection = (
  doc: Y.Doc,
  transaction: Y.Transaction,
): boolean =>
  changedTypesIncludeProjectionOwner(transaction.changedParentTypes, [
    doc.getMap(DOCUMENT_COLLECTIONS.meta),
    doc.getMap(DOCUMENT_COLLECTIONS.comments),
  ]);

export const useProjectDocumentRuntime = ({
  target,
  shown,
  readOnly,
  hostGeneration = 0,
  hostRetractedAt,
}: UseProjectDocumentRuntimeOptions): ProjectDocumentRuntime => {
  const { announcePolite } = useLiveAnnouncer();
  const report = useFailureReport();
  const { documentsAdapter: adapter, filesAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const [viewedEmbed, setViewedEmbed] = useState<FileEmbedDto | null>(null);
  const [removedEmbed, setRemovedEmbed] = useState<RemovedFileEmbed | null>(null);
  const fileEmbedsBindingRef = useRef<DocumentFileEmbedsBinding | null>(null);
  const docRef = useRef<Y.Doc | null>(null);
  const editorElementRef = useRef<HTMLElement | null>(null);
  const readOnlyRef = useRef(readOnly);
  const editorControllerRef = useRef<DocumentEditorRuntimeController | null>(
    null,
  );
  const authoritativeDocumentIdRef = useRef(
    target?.scope.documentId ?? "document-unavailable",
  );
  const authoritativeRefreshRef = useRef<(() => void) | null>(null);
  const pendingAuthoritativeRefreshRef = useRef(false);
  const [saveStatusMessages] = useState(() => createDocumentSaveStatusMessages());
  useEffect(() => () => saveStatusMessages.dispose(), [saveStatusMessages]);
  const characterLimitRef = useRef<number | null>(null);
  const [characterFill, setCharacterFill] = useState<DocumentCharacterFill>("room");
  const [characterLimitNotice, setCharacterLimitNotice] = useState<string | null>(null);
  const announcePoliteRef = useRef(announcePolite);
  const observedHostGenerationRef = useRef(hostGeneration);
  const [commentDraft, setCommentDraft] = useState("");
  const [commentFilter, setCommentFilterState] =
    useState<DocumentCommentFilter>("open");
  const [composerOpen, setComposerOpen] = useState(false);
  const composerOpenRef = useRef(false);
  useEffect(() => {
    composerOpenRef.current = composerOpen;
  }, [composerOpen]);
  const [fileBusy, setFileBusy] = useState(false);
  const [fileStatus, setFileStatus] = useState<string | null>(null);
  const [exportImagesPrompt, setExportImagesPrompt] = useState<DocumentExportImagesPrompt | null>(null);
  const exportImagesAnswerRef = useRef<((answer: DocumentExportImagesAnswer) => void) | null>(null);
  useEffect(() => () => exportImagesAnswerRef.current?.("cancel"), []);
  const [formattingState, setFormattingState] =
    useState<DocumentFormattingState>(() =>
      createUnavailableDocumentFormattingState(),
    );
  const [formattingStatus, setFormattingStatus] = useState<string | null>(null);
  const reportFileFailure = (failure: FailureMeaning, fixes?: FailureFixActions): void => {
    const status = report(failure, fixes);
    if (status) {
      setFormattingStatus(status);
    }
  };
  const [linkEditor, setLinkEditor] = useState<DocumentLinkEditorState>({
    error: null,
    href: "",
    open: false,
    selectedText: "",
  });
  const [selectionAnchor, setSelectionAnchor] =
    useState<DocumentCommentAnchor | null>(null);
  const [anchorResolutions, setAnchorResolutions] = useState<
    DocumentCommentAnchorResolution[]
  >([]);
  const [status, setStatus] = useState<ProjectDocumentRuntime["status"]>(
    target ? "loading" : "unavailable",
  );
  const [unavailableReason, setUnavailableReason] = useState<string | null>(
    target ? null : "Select a document to open it.",
  );
  const [projection, setProjection] = useState(() =>
    createEmptyDocumentProjection(),
  );
  const commentDecorationRevision = useMemo(
    () => JSON.stringify(projection.comments),
    [projection.comments],
  );
  const projectionRef = useRef(projection);
  const targetDocumentId = target?.scope.documentId ?? null;
  const targetHeading = target?.heading ?? null;
  const targetInitialContentState = target?.initialContentState ?? null;
  const targetSourceProjectId = target?.scope.sourceProjectId ?? null;
  const targetSpaceId = target?.scope.spaceId ?? null;
  const targetAuthority = target
    ? `${target.scope.acceptedEpoch ?? ""}:${target.scope.grantEpoch ?? ""}`
    : null;
  const [persistenceSession, setPersistenceSession] = useState(0);
  const [deniedPersistenceSession, setDeniedPersistenceSession] = useState<number | null>(null);
  const targetAuthorityRef = useRef(targetAuthority);
  targetAuthorityRef.current = targetAuthority;
  const sessionAuthorityRef = useRef(targetAuthority);

  useEffect(() => {
    announcePoliteRef.current = announcePolite;
  }, [announcePolite]);

  useEffect(() => {
    projectionRef.current = projection;
  }, [projection]);

  useEffect(() => {
    editorControllerRef.current?.refreshCommentDecorations();
  }, [commentDecorationRevision]);

  const openLinkEditor = useCallback(
    (request: DocumentLinkRequest) => {
      setLinkEditor({
        error: null,
        href: request.href,
        open: true,
        selectedText: request.selectedText,
      });
      setFormattingStatus("Link editor opened.");
      announcePoliteRef.current("Link editor opened.");
    },
    [],
  );
  const updateFormattingState = useCallback((nextState: DocumentFormattingState) => {
    setFormattingState((currentState) =>
      documentFormattingStatesEqual(currentState, nextState) ? currentState : nextState,
    );
  }, []);
  const updateSelectionAnchor = useCallback((nextAnchor: DocumentCommentAnchor | null) => {
    setSelectionAnchor((currentAnchor) =>
      documentCommentAnchorsEqual(currentAnchor, nextAnchor) ? currentAnchor : nextAnchor,
    );
  }, []);
  const updateAnchorResolutions = useCallback((nextResolutions: DocumentCommentAnchorResolution[]) => {
    setAnchorResolutions((currentResolutions) =>
      documentCommentAnchorResolutionsEqual(currentResolutions, nextResolutions)
        ? currentResolutions
        : nextResolutions,
    );
  }, []);

  const updateCharacterFill = useCallback((nextFill: DocumentCharacterFill) => {
    setCharacterFill(nextFill);
    setCharacterLimitNotice(null);
  }, []);
  const refuseCharacterLimitAddition = useCallback(() => {
    setCharacterLimitNotice(documentAdditionTooLargeMessage);
    announcePoliteRef.current(documentAdditionTooLargeMessage);
  }, []);

  const mountEditorForCurrentDoc = useCallback(
    (element = editorElementRef.current) => {
      editorControllerRef.current?.destroy();
      editorControllerRef.current = null;

      const doc = docRef.current;
      const characterLimit = characterLimitRef.current;
      if (!element || !doc || characterLimit === null) {
        return;
      }

      editorControllerRef.current = mountDocumentEditor({
        characterLimit,
        element,
        yDoc: doc,
        fileEmbeds: fileEmbedsBindingRef.current,
        comments: () => projectionRef.current.comments,
        editable: () => !readOnlyRef.current,
        onFormattingStateChange: updateFormattingState,
        onLinkRequest: openLinkEditor,
        onSelectionAnchorChange: updateSelectionAnchor,
        publishesEveryCommentTargetEdit: () => composerOpenRef.current,
        onAnchorResolutionsChange: updateAnchorResolutions,
        onCharacterFillChange: updateCharacterFill,
        onCharacterLimitRefusal: refuseCharacterLimitAddition,
      });
    },
    [
      openLinkEditor,
      refuseCharacterLimitAddition,
      updateAnchorResolutions,
      updateCharacterFill,
      updateFormattingState,
      updateSelectionAnchor,
    ],
  );

  useEffect(() => {
    readOnlyRef.current = readOnly;
    editorControllerRef.current?.refreshEditable();
  }, [readOnly]);

  const bindEditorElement = useCallback(
    (element: HTMLElement | null) => {
      editorElementRef.current = element;
      if (element) mountEditorForCurrentDoc(element);
    },
    [mountEditorForCurrentDoc],
  );

  useEffect(() => {
    if (
      !targetDocumentId ||
      !targetHeading ||
      !targetSourceProjectId ||
      !targetSpaceId
    ) {
      editorControllerRef.current?.destroy();
      editorControllerRef.current = null;
      if (docRef.current) {
        docRef.current.destroy();
        docRef.current = null;
      }
      authoritativeDocumentIdRef.current = "document-unavailable";
      authoritativeRefreshRef.current = null;
      setStatus("unavailable");
      setUnavailableReason("Select a document to open it.");
      setProjection(createEmptyDocumentProjection());
      setSelectionAnchor(null);
      setAnchorResolutions([]);
      setComposerOpen(false);
      setCommentDraft("");
      setFileBusy(false);
      setFileStatus(null);
      setFormattingState(createUnavailableDocumentFormattingState());
      setFormattingStatus(null);
      setLinkEditor(createClosedLinkEditorState());
      return;
    }

    const documentId = targetDocumentId;
    const sourceProjectId = targetSourceProjectId;
    const spaceId = targetSpaceId;
    authoritativeDocumentIdRef.current = documentId;
    setStatus("loading");
    setUnavailableReason(null);
    setProjection(createEmptyDocumentProjection());
    setSelectionAnchor(null);
    setAnchorResolutions([]);
    setComposerOpen(false);
    setCommentDraft("");
    setFileBusy(false);
    setFileStatus(null);
    setFormattingState(createUnavailableDocumentFormattingState());
    setFormattingStatus(null);
    setLinkEditor(createClosedLinkEditorState());
    let disposed = false;
    let hydrating = false;
    let attachedDoc: Y.Doc | null = null;
    let activeDocumentId = documentId;
    let activeVersion: string | null = null;
    let localEditGeneration = 0;
    let authoritativeRefreshTimer: ReturnType<typeof setTimeout> | null = null;

    const disableMountedDocument = (reason: string | null, unsavedChangesLost = false) => {
      if (disposed) {
        return;
      }
      const refusal = describeDocumentHostRefusal(reason);
      const message = unsavedChangesLost
        ? `${refusal} Your last changes weren't saved.`
        : refusal;
      editorControllerRef.current?.destroy();
      editorControllerRef.current = null;
      setStatus("unavailable");
      setUnavailableReason(message);
      setSelectionAnchor(null);
      setAnchorResolutions([]);
      setComposerOpen(false);
      setCommentDraft("");
      setFileBusy(false);
      setFormattingState(createUnavailableDocumentFormattingState());
      setFormattingStatus(null);
      setLinkEditor(createClosedLinkEditorState());
      announcePoliteRef.current(message);
    };

    const syncProjection = (doc: Y.Doc) => {
      const nextProjection = projectDocument(readDocument(doc));
      setProjection(nextProjection);
    };

    const scheduleProjectionSync = createDocumentProjectionSyncScheduler({
      currentDocument: () => docRef.current,
      isDisposed: () => disposed,
      sync: syncProjection,
    });

    const detachDoc = (doc: Y.Doc) => {
      doc.off("update", handleUpdate);
      doc.destroy();
      if (docRef.current === doc) {
        docRef.current = null;
      }
      if (attachedDoc === doc) {
        attachedDoc = null;
      }
    };

    const attachDoc = (doc: Y.Doc) => {
      attachedDoc = doc;
      docRef.current = doc;
      doc.on("update", handleUpdate);
      syncProjection(doc);
      mountEditorForCurrentDoc();
      const currentFormattingState = editorControllerRef.current?.formattingState();
      if (currentFormattingState) {
        updateFormattingState(currentFormattingState);
      }
    };

    const createHydratedDocument = async () => {
      const doc = new Y.Doc();
      try {
        const authoritativeDocument = await persistence.attach(doc);
        doc.clientID = authoritativeDocument.writerClientId;
        return { doc, authoritativeDocument };
      } catch (error) {
        doc.destroy();
        throw error;
      }
    };

    const refreshFromAuthoritativeHost = async (
      expectedLocalEditGeneration: number,
    ) => {
      const requestedDocumentId = activeDocumentId;
      const response = await adapter.getProjectDocument({
        spaceId,
        sourceProjectId,
        documentId: requestedDocumentId,
        knownVersion: activeVersion,
      });
      if (expectedLocalEditGeneration !== localEditGeneration) {
        authoritativeRefreshRef.current?.();
        return;
      }
      if (disposed) {
        return;
      }
      if (response.unavailableReason || !response.document) {
        disableMountedDocument(response.unavailableReason);
        return;
      }
      if (persistence.status().kind === "denied") {
        return;
      }

      const doc = docRef.current;
      if (
        !doc ||
        response.document.documentId !== requestedDocumentId
      ) {
        return;
      }

      setUnavailableReason(null);
      setStatus("ready");
      doc.clientID = response.document.writerClientId;
      if (response.document.version === activeVersion) {
        return;
      }

      if (response.document.state === null) {
        return;
      }

      const remoteState = response.document.state;
      editorControllerRef.current?.checkpoint("host-refresh-before");
      Y.applyUpdate(doc, remoteState, PROVIDER_ORIGIN);
      doc.clientID = response.document.writerClientId;
      editorControllerRef.current?.checkpoint("host-refresh-after");
      activeVersion = response.document.version;
    };

    const drainPendingAuthoritativeRefresh = () => {
      if (!pendingAuthoritativeRefreshRef.current) {
        return;
      }
      pendingAuthoritativeRefreshRef.current = false;
      authoritativeRefreshRef.current?.();
    };

    const startHydration = () => {
      if (disposed) {
        return;
      }
      if (hydrating) {
        pendingAuthoritativeRefreshRef.current = true;
        return;
      }
      hydrating = true;
      setStatus("loading");
      setUnavailableReason(null);

      void (async () => {
        const hydrated = await createHydratedDocument();
        if (disposed) {
          detachDoc(hydrated.doc);
          return;
        }

        const loaded = hydrated.authoritativeDocument;
        characterLimitRef.current = loaded.characterLimit;
        activeVersion = loaded.version;
        activeDocumentId = loaded.documentId;
        authoritativeDocumentIdRef.current = loaded.documentId;
        attachDoc(hydrated.doc);
        if (loaded.state === null && targetInitialContentState === "host-confirmed-new-empty") {
          replaceDocument(hydrated.doc, {
            title: targetHeading,
            updatedAt: loaded.updatedAt,
            blocks: [{ id: `${loaded.documentId}-block-1`, kind: "paragraph", text: "" }],
            comments: []
          });
        }
        setStatus("ready");
        setUnavailableReason(null);
        hydrating = false;
        drainPendingAuthoritativeRefresh();
      })().catch((error: unknown) => {
        if (disposed) {
          return;
        }
        hydrating = false;
        disableMountedDocument(error instanceof Error ? error.message : null);
        drainPendingAuthoritativeRefresh();
      });
    };

    const applySaveSuccess = (
      response: Awaited<ReturnType<FacetsDocumentsAdapter["saveDocumentUpdate"]>>,
      sourceDoc: Y.Doc | null,
    ) => {
      activeDocumentId = response.documentId;
      if (!disposed && sourceDoc) {
        editorControllerRef.current?.checkpoint("host-confirmed");
        authoritativeDocumentIdRef.current = response.documentId;
        setUnavailableReason(null);
        setStatus("ready");
      }
    };

    sessionAuthorityRef.current = targetAuthorityRef.current;
    const persistence = createProjectDocumentPersistence({
      adapter,
      scope: { spaceId, sourceProjectId, documentId },
      onSaveSuccess: applySaveSuccess,
      onDenied: (reason) => {
        if (disposed) return;
        setDeniedPersistenceSession(persistenceSession);
        disableMountedDocument(reason, true);
      }
    });
    saveStatusMessages.update(persistence.status());
    const stopSaveStatus = persistence.subscribe(() => {
      if (!disposed) saveStatusMessages.update(persistence.status());
    });

    const scheduleAuthoritativeRefresh = () => {
      if (disposed) {
        return;
      }
      if (hydrating) {
        pendingAuthoritativeRefreshRef.current = true;
        return;
      }
      if (!docRef.current) {
        startHydration();
        return;
      }
      if (authoritativeRefreshTimer !== null) {
        clearTimeout(authoritativeRefreshTimer);
      }
      authoritativeRefreshTimer = setTimeout(() => {
        authoritativeRefreshTimer = null;
        const expectedLocalEditGeneration = localEditGeneration;
        const loadAfterFlush = async () => {
          if (expectedLocalEditGeneration !== localEditGeneration) {
            scheduleAuthoritativeRefresh();
            return;
          }
          await refreshFromAuthoritativeHost(expectedLocalEditGeneration).catch(
            () => disableMountedDocument("host-authority-unavailable"),
          );
        };
        void persistence
          .flushed()
          .then(loadAfterFlush, loadAfterFlush);
      }, DOCUMENT_AUTHORITATIVE_REFRESH_DEBOUNCE_MS);
    };
    authoritativeRefreshRef.current = scheduleAuthoritativeRefresh;

    const handleUpdate = (
      _update: Uint8Array,
      origin: unknown,
      _updatedDoc: Y.Doc,
      transaction: Y.Transaction,
    ) => {
      const doc = docRef.current;
      if (!doc) {
        return;
      }

      if (documentTransactionNeedsReactProjection(doc, transaction)) {
        scheduleProjectionSync();
      }
      if (
        !hydrating &&
        origin !== DOCUMENT_AUTHORITATIVE_REFRESH_ORIGIN
      ) {
        localEditGeneration += 1;
        if (authoritativeRefreshTimer !== null) {
          scheduleAuthoritativeRefresh();
        }
      }
    };

    startHydration();

    return () => {
      stopSaveStatus();
      if (authoritativeRefreshTimer !== null) {
        clearTimeout(authoritativeRefreshTimer);
        authoritativeRefreshTimer = null;
      }
      disposed = true;
      pendingAuthoritativeRefreshRef.current = false;
      authoritativeRefreshRef.current = null;
      const editor = editorControllerRef.current;
      const doc = attachedDoc;
      editorControllerRef.current = null;
      if (docRef.current === doc) docRef.current = null;
      attachedDoc = null;
      void fileEmbedsSettled(documentId).then(() => {
        persistence.detach();
        editor?.destroy();
        doc?.off("update", handleUpdate);
        doc?.destroy();
      });
    };
  }, [
    adapter,
    announcePolite,
    hostRetractedAt,
    mountEditorForCurrentDoc,
    persistenceSession,
    saveStatusMessages,
    targetDocumentId,
    targetHeading,
    targetInitialContentState,
    targetSourceProjectId,
    targetSpaceId,
  ]);

  useEffect(() => {
    if (deniedPersistenceSession === persistenceSession && sessionAuthorityRef.current !== targetAuthority) {
      setPersistenceSession((session) => session + 1);
    }
  }, [deniedPersistenceSession, persistenceSession, targetAuthority]);

  useEffect(() => {
    if (!shown || observedHostGenerationRef.current === hostGeneration) {
      return;
    }
    observedHostGenerationRef.current = hostGeneration;
    const refresh = authoritativeRefreshRef.current;
    if (!refresh) {
      pendingAuthoritativeRefreshRef.current = true;
      return;
    }
    refresh();
  }, [hostGeneration, shown]);

  const comments = useMemo(
    () =>
      toCommentViewModels(
        selectDocumentCommentsByFilter(projection.comments, commentFilter),
        anchorResolutions,
      ),
    [anchorResolutions, commentFilter, projection.comments],
  );

  const selectionAnchorLabel = selectionAnchor
    ? selectionAnchor.selectedText
      ? `"${selectionAnchor.selectedText}" in ${selectionAnchor.preview}`
      : selectionAnchor.preview
    : "Select a paragraph in the editor to add a comment.";

  const runFormattingCommand = (commandId: DocumentFormattingCommandId) => {
    const result = editorControllerRef.current?.runFormattingCommand(commandId) ?? {
      status: "disabled" as const,
      message: "The document editor is unavailable.",
    };

    if (result.status === "link-requested") {
      return;
    }

    setFormattingStatus(result.message);
    announcePolite(result.message);
  };

  const setLinkHref = (value: string) => {
    setLinkEditor((current) => ({
      ...current,
      error: null,
      href: value,
    }));
  };

  const cancelLinkEditing = () => {
    editorControllerRef.current?.restoreFormattingSelection();
    setLinkEditor(createClosedLinkEditorState());
    setFormattingStatus("Link editing cancelled.");
    announcePolite("Link editing cancelled.");
  };

  const applyLink = () => {
    const result = editorControllerRef.current?.applyLink(linkEditor.href) ?? {
      status: "disabled" as const,
      message: "The document editor is unavailable.",
    };

    if (result.status === "denied") {
      setLinkEditor((current) => ({ ...current, error: result.message }));
      setFormattingStatus(report(unreasonedFailure(result.message)));
      return;
    }

    setFormattingStatus(result.message);
    announcePolite(result.message);
    if (result.status === "applied") {
      setLinkEditor(createClosedLinkEditorState());
    }
  };

  const openEmbedExternally = (embed: FileEmbedDto) => {
    if (!target) return;
    const identity = {
      fileId: embed.fileId,
      spaceId: embed.spaceId,
      sourceProjectId: target.scope.sourceProjectId,
    };
    void (
      embed.openAction.kind === "saveCopyOnly"
        ? filesAdapter.exportFile(identity)
        : filesAdapter.openExternally(identity)
    )
      .then((result) => {
        if (result.unavailableReason) {
          reportFileFailure(filesUnavailableMeaning(result.unavailableReason), {
            retry: { label: "Try again", run: () => openEmbedExternally(embed) },
          });
        }
      })
      .catch(() =>
        reportFileFailure(unreasonedFailure("Facets couldn't open this file."), {
          retry: { label: "Try again", run: () => openEmbedExternally(embed) },
        })
      );
  };
  fileEmbedsBindingRef.current = target
    ? {
        scope: target.scope,
        queryClient,
        adapter,
        documentTitle: () => projectionRef.current.title || targetHeading || "Document",
        openEmbed: (embed) => {
          switch (embed.openAction.kind) {
            case "viewInApp":
              setViewedEmbed(embed);
              return;
            case "openInDefaultApp":
            case "saveCopyOnly":
              openEmbedExternally(embed);
              return;
            case "unavailable":
              reportFileFailure(filesUnavailableMeaning(embed.openAction.reason));
              return;
            default: {
              const unreachable: never = embed.openAction;
              return unreachable;
            }
          }
        },
        onEmbedRemoved: (fileId) => {
          const embed = queryClient.getQueryData<FileEmbedDto | null>(
            documentsQueryKeys.fileEmbed(target.scope.spaceId, fileId),
          );
          if (
            !embed ||
            embed.availability !== "live" ||
            !embed.permittedActions.includes("delete-permanently")
          ) {
            return;
          }
          void filesAdapter
            .prepareDelete({
              fileId,
              spaceId: target.scope.spaceId,
              sourceProjectId: target.scope.sourceProjectId,
            })
            .then((response) => {
              if (!response.summary?.deleteAllowed) return;
              setRemovedEmbed({
                fileId,
                displayName: embed.displayName,
                usedElsewhere: response.summary.usedInDocuments
                  .filter((document) => document.documentId !== target.scope.documentId)
                  .map((document) => document.title ?? "Untitled document"),
              });
            })
            .catch(() => undefined);
        },
        onEmbedNotAdded: (unavailableReason) =>
          reportFileFailure(
            unavailableReason
              ? filesUnavailableMeaning(unavailableReason)
              : unreasonedFailure("The file couldn't be added."),
          ),
      }
    : null;

  const reportDocumentFileFailure = (failure: FailureMeaning, fixes?: FailureFixActions): void => {
    setFileStatus(report(failure, fixes));
  };

  const importMarkdown = (): void => {
    if (fileBusy) {
      return;
    }

    setFileBusy(true);
    setFileStatus("Opening Markdown file picker.");
    void (async () => {
      const response = await adapter.importMarkdown();
      if (response.status === "cancelled") {
        setFileStatus(null);
        return;
      }

      if (response.unavailableReason) {
        reportDocumentFileFailure(documentFileFailure(response.unavailableReason), {
          retry: {
            label: response.unavailableReason === "authority-unavailable" ? "Try again" : "Choose another file",
            run: importMarkdown,
          },
        });
        return;
      }

      if (response.status !== "selected" || response.markdown === null) {
        reportDocumentFileFailure(unreasonedFailure("Facets couldn't import this Markdown file."), {
          retry: { label: "Try again", run: importMarkdown },
        });
        return;
      }

      const imported = editorControllerRef.current?.importMarkdown(response.markdown) ?? {
        status: "denied" as const,
        unavailableReason: "The document editor is unavailable."
      };
      if (imported.status === "denied") {
        reportDocumentFileFailure(unreasonedFailure(imported.unavailableReason ?? "Facets couldn't import this Markdown file."), {
          retry: { label: "Choose another file", run: importMarkdown },
        });
        return;
      }

      setFileStatus("Markdown imported.");
      announcePolite("Markdown imported.");
    })()
      .catch(() => {
        reportDocumentFileFailure(unreasonedFailure("Facets couldn't import this Markdown file."), {
          retry: { label: "Try again", run: importMarkdown },
        });
      })
      .finally(() => {
        setFileBusy(false);
      });
  };

  const askAboutImages = (prompt: DocumentExportImagesPrompt): Promise<DocumentExportImagesAnswer> =>
    new Promise((resolve) => {
      exportImagesAnswerRef.current?.("cancel");
      exportImagesAnswerRef.current = resolve;
      setExportImagesPrompt(prompt);
    });

  const answerExportImagesPrompt = (answer: DocumentExportImagesAnswer): void => {
    const resolve = exportImagesAnswerRef.current;
    exportImagesAnswerRef.current = null;
    setExportImagesPrompt(null);
    resolve?.(answer);
  };

  const exportDocument = (format: DocumentFileFormat): void => {
    if (fileBusy) {
      return;
    }

    const controller = editorControllerRef.current;
    const exportTarget = target;
    if (!controller || !exportTarget) {
      reportDocumentFileFailure(unreasonedFailure("Facets couldn't export this document."));
      return;
    }
    const spaceId = exportTarget.scope.spaceId;
    const stem = safeExportFileStem(projection.title || targetHeading || "Facets document");
    const retry = { label: "Try again", run: () => exportDocument(format) };
    const queryEmbeds = async (): Promise<FileEmbedDto[]> => {
      const fileIds = controller.fileEmbedIds();
      return fileIds.length === 0 ? [] : (await adapter.queryFileEmbeds({ spaceId, fileIds })).embeds;
    };
    const previewOnly = (embed: FileEmbedDto) =>
      embed.availability === "live" && embed.display.kind === "image" && embed.display.local === "preview";

    setFileBusy(true);
    setFileStatus(`Preparing the ${exportFormatNames[format]} export.`);
    void (async (): Promise<ExportDocumentResponseDto | null> => {
      let embeds = await queryEmbeds();
      const missing = embeds.filter(previewOnly);
      if (missing.length > 0) {
        const answer = await askAboutImages({ format, count: missing.length, downloadFailed: false });
        if (answer === "cancel") {
          return null;
        }
        if (answer === "download") {
          setFileStatus(missing.length === 1 ? "Downloading 1 image." : `Downloading ${missing.length} images.`);
          const downloaded = await Promise.all(
            missing.map((embed) =>
              filesAdapter
                .materializeFile({ fileId: embed.fileId, spaceId, sourceProjectId: exportTarget.scope.sourceProjectId })
                .then((response) => response.file !== null)
                .catch(() => false)
            )
          );
          const failed = downloaded.filter((ok) => !ok).length;
          if (failed > 0 && (await askAboutImages({ format, count: failed, downloadFailed: true })) !== "continue") {
            return null;
          }
          embeds = await queryEmbeds();
        }
      }
      const doc = controller.currentDocument();
      if (!doc) {
        throw new Error("document-export-unavailable");
      }
      setFileStatus(`Choosing where to save the ${exportFormatNames[format]}.`);
      const live = embeds.filter((embed) => embed.availability === "live");
      const images = new Map(live.filter((embed) => embed.display.kind === "image").map((embed) => [embed.fileId, embed]));
      const rendition = (embed: FileEmbedDto): "original" | "preview" =>
        embed.display.kind === "image" && embed.display.local === "preview" ? "preview" : "original";
      switch (format) {
        case "markdown": {
          const attachmentsFolderPlaceholder = crypto.randomUUID();
          const usedNames = new Set<string>();
          const attachments = live.map((embed) => {
            const base = sanitizeMarkdownExportComponent(embed.displayName) || "Attached file";
            let fileName = base;
            for (let copy = 2; usedNames.has(fileName); copy += 1) fileName = `${copy} ${base}`;
            usedNames.add(fileName);
            return { embed, fileName };
          });
          const markdown = controller.exportMarkdown(
            new Map(
              attachments.map(({ embed, fileName }) => [
                embed.fileId,
                { label: embed.displayName, href: markdownSideFileHref(attachmentsFolderPlaceholder, fileName) }
              ])
            )
          );
          if (markdown === null) {
            throw new Error("document-export-unavailable");
          }
          return adapter.exportDocument({
            suggestedFileStem: stem,
            content: { format: "markdown", markdown, attachmentsFolderPlaceholder },
            attachments: attachments.map(({ embed, fileName }) => ({
              spaceId,
              fileId: embed.fileId,
              fileName,
              rendition: rendition(embed)
            }))
          });
        }
        case "word": {
          const labels = new Map(embeds.map((embed) => [embed.fileId, embed.displayName]));
          return adapter.exportDocument({
            suggestedFileStem: stem,
            content: {
              format: "word",
              blocks: documentExportBlocks(doc, (fileId, alt) => ({
                label: alt || labels.get(fileId) || "Attached file",
                image: images.has(fileId) || (labels.has(fileId) && !live.some((embed) => embed.fileId === fileId))
              }))
            },
            attachments: [...images.values()].map((embed) => ({
              spaceId,
              fileId: embed.fileId,
              fileName: embed.displayName,
              rendition: rendition(embed)
            }))
          });
        }
        case "pdf": {
          const printed = mountDocumentPrint(
            doc,
            new Map(
              embeds
                .filter((embed) => embed.availability !== "live" || embed.display.kind === "image")
                .map((embed) => [
                  embed.fileId,
                  {
                    label: embed.displayName || "Attached file",
                    src: embed.availability === "live" ? fileEmbedUrl(spaceId, embed.fileId, rendition(embed)) : null
                  }
                ])
            )
          );
          try {
            await printed.ready;
            return await adapter.exportDocument({ suggestedFileStem: stem, content: { format: "pdf" }, attachments: [] });
          } finally {
            printed.remove();
          }
        }
      }
    })()
      .then((response) => {
        if (response === null) {
          setFileStatus(null);
          return;
        }
        if (response.unavailableReason) {
          reportDocumentFileFailure(documentFileFailure(response.unavailableReason, format), {
            retry: {
              label: response.unavailableReason === "authority-unavailable" || response.unavailableReason === "print-failed"
                ? "Try again"
                : "Choose another folder",
              run: () => exportDocument(format),
            },
          });
          return;
        }
        if (response.status === "written") {
          const done = `${exportFormatTitles[format]} exported.`;
          setFileStatus(done);
          announcePolite(done);
          return;
        }

        if (response.status === "cancelled") {
          setFileStatus(null);
          return;
        }

        reportDocumentFileFailure(unreasonedFailure("Facets couldn't export this document."), { retry });
      })
      .catch(() => {
        reportDocumentFileFailure(unreasonedFailure("Facets couldn't export this document."), { retry });
      })
      .finally(() => {
        setFileBusy(false);
      });
  };

  return {
    viewedEmbed,
    removedEmbed,
    keepRemovedEmbedInFiles: () => setRemovedEmbed(null),
    deleteRemovedEmbed: () => {
      if (!removedEmbed || !target) return;
      setRemovedEmbed(null);
      void filesAdapter
        .deleteFile({
          fileId: removedEmbed.fileId,
          spaceId: target.scope.spaceId,
          sourceProjectId: target.scope.sourceProjectId,
          clientMutationId: crypto.randomUUID(),
        })
        .then((response) => {
          if (response.status === "applied") {
            announcePolite(`${removedEmbed.displayName} was deleted.`);
            return;
          }
          reportFileFailure(
            response.unavailableReason
              ? filesUnavailableMeaning(response.unavailableReason)
              : unreasonedFailure("Facets couldn't delete this file."),
          );
        })
        .catch(() => reportFileFailure(unreasonedFailure("Facets couldn't delete this file.")));
    },
    closeEmbedViewer: () => setViewedEmbed(null),
    openViewedEmbedInDefaultApp: () => {
      if (viewedEmbed) openEmbedExternally(viewedEmbed);
    },
    status,
    saveStatusMessages,
    characterLimitStatus: characterLimitNotice ?? documentCharacterFillMessages[characterFill],
    documentId: authoritativeDocumentIdRef.current,
    heading: projection.title || targetHeading || "Document",
    updatedAtLabel: formatDocumentUpdatedAt(projection.updatedAt),
    unavailableReason,
    blocks: projection.blocks,
    commentFilter,
    comments,
    totalComments: projection.totalComments,
    openComments: projection.openComments,
    resolvedComments: projection.resolvedComments,
    commentDraft,
    composerOpen,
    selectionAnchor,
    selectionAnchorLabel,
    canAddComment: selectionAnchor !== null,
    bindEditorElement,
    fileBusy,
    fileStatus,
    formattingState,
    formattingStatus,
    linkEditor,
    applyLink,
    cancelLinkEditing,
    importMarkdown,
    exportDocument,
    exportImagesPrompt,
    answerExportImagesPrompt,
    runFormattingCommand,
    setLinkHref,
    focusCommentAnchor: (commentId) => {
      const current = projection.comments.find(
        (comment) => comment.id === commentId,
      );
      if (!current) {
        return;
      }

      const result =
        editorControllerRef.current?.focusAnchor(current) ?? "unresolved";
      if (result === "unresolved") {
        announcePolite(
          "Comment anchor not resolved. Moved to the document start.",
        );
      }
    },
    recoverCommentAnchor: (commentId) => {
      const current = projection.comments.find(
        (comment) => comment.id === commentId,
      );
      if (!current) {
        return;
      }

      editorControllerRef.current?.focusDocumentStart();
      announcePolite(
        "Move to the intended text, then reopen the composer to create a fresh anchored comment.",
      );
    },
    setCommentDraft,
    setCommentFilter: (filter) => {
      setCommentFilterState(filter);
      announcePolite(`Showing ${filter === "all" ? "all" : filter} comments.`);
    },
    openCommentComposer: () => {
      const anchor = editorControllerRef.current?.selectionAnchor() ?? null;
      updateSelectionAnchor(anchor);
      if (!anchor) {
        return;
      }

      setComposerOpen(true);
      announcePolite(`Comment composer opened for ${anchor.preview}.`);
    },
    closeCommentComposer: () => {
      setComposerOpen(false);
      setCommentDraft("");
    },
    submitComment: () => {
      const doc = docRef.current;
      const body = commentDraft.trim();
      const activeDocumentId = authoritativeDocumentIdRef.current;

      const anchor = editorControllerRef.current?.selectionAnchor() ?? null;
      if (!doc || !anchor || body.length === 0) {
        return;
      }

      const now = new Date().toISOString();
      addDocumentComment(doc, {
        id: `comment-${activeDocumentId}-${now}`,
        body,
        status: "open",
        anchor,
        authorName: "Local author",
        createdAt: now,
        updatedAt: now,
      });
      setCommentDraft("");
      setComposerOpen(false);
      announcePolite("Comment added.");
    },
    toggleCommentStatus: (commentId) => {
      const doc = docRef.current;
      const current = projection.comments.find(
        (comment) => comment.id === commentId,
      );
      if (!doc || !current) {
        return;
      }

      const nextStatus = current.status === "open" ? "resolved" : "open";
      setDocumentCommentStatus(
        doc,
        commentId,
        nextStatus,
        new Date().toISOString(),
      );
      announcePolite(
        nextStatus === "resolved" ? "Comment resolved." : "Comment reopened.",
      );
    },
  };
};

const exportFormatNames: Record<DocumentFileFormat, string> = {
  markdown: "Markdown file",
  pdf: "PDF",
  word: "Word document",
};

const exportFormatTitles: Record<DocumentFileFormat, string> = {
  markdown: "Markdown",
  pdf: "PDF",
  word: "Word document",
};

const safeExportFileStem = (value: string): string => {
  const sanitized = value
    .replace(/[\\/:]/g, "-")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^\.+|\.+$/g, "");
  return sanitized.length > 0 ? sanitized : "Facets document";
};

const createClosedLinkEditorState = (): DocumentLinkEditorState => ({
  error: null,
  href: "",
  open: false,
  selectedText: "",
});

const documentCommentAnchorsEqual = (
  left: DocumentCommentAnchor | null,
  right: DocumentCommentAnchor | null,
): boolean => {
  if (left === right) {
    return true;
  }
  if (!left || !right) {
    return false;
  }
  return (
    left.preview === right.preview &&
    left.selectedText === right.selectedText &&
    documentRelativePositionsEqual(left.start, right.start) &&
    documentRelativePositionsEqual(left.end, right.end)
  );
};

const documentRelativePositionsEqual = (
  left: DocumentCommentAnchor["start"],
  right: DocumentCommentAnchor["start"],
): boolean =>
  JSON.stringify(left) === JSON.stringify(right);

const documentCommentAnchorResolutionsEqual = (
  left: DocumentCommentAnchorResolution[],
  right: DocumentCommentAnchorResolution[],
): boolean =>
  left.length === right.length &&
  left.every((resolution, index) =>
    resolution.commentId === right[index]?.commentId &&
    resolution.status === right[index]?.status,
  );

const toCommentViewModels = (
  comments: ReturnType<typeof selectDocumentCommentsByFilter>,
  resolutions: DocumentCommentAnchorResolution[],
): DocumentCommentViewModel[] => {
  const resolutionByCommentId = new Map(
    resolutions.map((resolution) => [resolution.commentId, resolution.status]),
  );
  return comments.map((comment) => ({
    ...comment,
    anchorResolution: resolutionByCommentId.get(comment.id) ?? "unresolved",
  }));
};

export const createEmptyDocumentProjection = () => {
  const doc = new Y.Doc();
  try {
    return projectDocument(readDocument(doc));
  } finally {
    doc.destroy();
  }
};

const formatDocumentUpdatedAt = (value: string | null): string | null => {
  const parsed = value ? new Date(value) : null;
  return parsed && Number.isFinite(parsed.getTime())
    ? formatDisplayDateTime(parsed, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })
    : null;
};
