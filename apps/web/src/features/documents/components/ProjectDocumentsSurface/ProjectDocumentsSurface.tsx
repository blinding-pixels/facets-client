import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import { useEffect, useRef, type ReactNode } from "react";
import type { ProjectDocumentsRuntime } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface ProjectDocumentsSurfaceProps {
  editorSurface: ReactNode;
  focused?: boolean;
  readOnly?: boolean;
  runtime: ProjectDocumentsRuntime;
}

export const ProjectDocumentsSurface = ({
  editorSurface,
  focused = false,
  readOnly = false,
  runtime,
}: ProjectDocumentsSurfaceProps) => {
  const measurementRef = useReadMeasurementCommit(["project_document_list"], runtime.status === "ready");
  const buttonRefs = useRef(new Map<string, HTMLButtonElement>());
  const listHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const previousIsCreatingRef = useRef(runtime.isCreatingDocument);
  const previousCountRef = useRef(runtime.documentItems.length);
  const previousDocumentIdsRef = useRef(runtime.documentItems.map((document) => document.documentId));
  const previousLastDeletedDocumentIdRef = useRef(runtime.lastDeletedDocumentId);

  useEffect(() => {
    const previousDocumentIds = previousDocumentIdsRef.current;
    const currentDocumentIds = runtime.documentItems.map((document) => document.documentId);
    const shouldFocusNewDocument =
      previousIsCreatingRef.current &&
      !runtime.isCreatingDocument &&
      runtime.documentItems.length > previousCountRef.current &&
      runtime.activeDocumentId !== null;

    if (shouldFocusNewDocument) {
      const activeDocumentId = runtime.activeDocumentId;
      if (activeDocumentId) {
        buttonRefs.current.get(activeDocumentId)?.focus();
      }
    }

    const deletedDocumentId =
      runtime.lastDeletedDocumentId !== previousLastDeletedDocumentIdRef.current
        ? runtime.lastDeletedDocumentId
        : null;
    if (deletedDocumentId) {
      const removedIndex = previousDocumentIds.indexOf(deletedDocumentId);
      const fallbackIndex = removedIndex >= 0
        ? Math.min(removedIndex, currentDocumentIds.length - 1)
        : -1;
      const nextFocusId =
        runtime.activeDocumentId ??
        (fallbackIndex >= 0 ? currentDocumentIds[fallbackIndex] : null);
      if (nextFocusId) {
        buttonRefs.current.get(nextFocusId)?.focus();
      } else {
        listHeadingRef.current?.focus();
      }
    }

    previousIsCreatingRef.current = runtime.isCreatingDocument;
    previousCountRef.current = runtime.documentItems.length;
    previousDocumentIdsRef.current = currentDocumentIds;
    previousLastDeletedDocumentIdRef.current = runtime.lastDeletedDocumentId;
  }, [
    runtime.activeDocumentId,
    runtime.documentItems,
    runtime.isCreatingDocument,
    runtime.lastDeletedDocumentId,
  ]);

  return (
    <section ref={measurementRef} className="grid gap-lg" aria-labelledby="project-documents-heading">
      <div className={focused ? "sr-only" : "flex flex-wrap items-center justify-between gap-sm"}>
        <h2 id="project-documents-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          {runtime.heading}
        </h2>
        {!readOnly && !focused ? (
          <BusyButton
            type="button"
            onClick={runtime.createDocument}
            disabled={runtime.status !== "ready"}
            busy={runtime.isCreatingDocument}
            className="ghost-button interactive-fold min-h-[var(--control-height)] bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
          >
            {runtime.isCreatingDocument ? "Creating…" : "New document"}
          </BusyButton>
        ) : null}
      </div>

      {runtime.status === "unavailable" ? (
        <section
          className="paper-card grid gap-sm p-md"
          aria-labelledby="project-documents-unavailable-heading"
        >
          <h3 id="project-documents-unavailable-heading" className="m-0 font-serif text-heading-3 tracking-heading">
            Documents status
          </h3>
          <p role="status" className="m-0 text-body-sm text-text-secondary">
            {runtime.unavailableReason ?? "The Project documents surface is unavailable."}
          </p>
        </section>
      ) : runtime.status === "loading" ? null : (
        <div className={focused ? "grid" : "grid gap-lg xl:grid-cols-[18rem_minmax(0,1fr)]"}>
          <section hidden={focused} className="paper-card grid content-start gap-sm p-md" aria-labelledby="project-documents-list-heading">
            <div className="grid gap-2xs">
              <h3
                ref={listHeadingRef}
                id="project-documents-list-heading"
                tabIndex={-1}
                className="m-0 font-serif text-heading-3 tracking-heading"
              >
                Project documents
              </h3>
            </div>
            {runtime.documentItems.length === 0 ? (
              <p className="m-0 text-body-sm text-text-secondary">
                {readOnly ? "No documents in this local copy." : "No documents yet. Create the first project document."}
              </p>
            ) : (
              <ul className="m-0 grid list-none gap-2xs p-0" aria-label="Project documents">
                {runtime.documentItems.map((document) => (
                  <li key={document.documentId} className="grid grid-cols-[minmax(0,1fr)_auto] gap-2xs">
                    <button
                      ref={(node) => {
                        if (node) {
                          buttonRefs.current.set(document.documentId, node);
                          return;
                        }
                        buttonRefs.current.delete(document.documentId);
                      }}
                      type="button"
                      onClick={() => runtime.selectDocument(document.documentId)}
                      aria-pressed={document.selected}
                      aria-disabled={document.arriving || undefined}
                      aria-label={document.arriving ? document.label : `Open ${document.label}`}
                      aria-describedby={document.arriving ? `project-document-${document.documentId}-arriving` : undefined}
                      className={document.arriving
                        ? "paper-ghost grid w-full gap-2xs px-sm py-sm text-left"
                        : "ghost-button interactive-fold grid w-full gap-2xs bg-surface-highest px-sm py-sm text-left text-text"}
                    >
                      <span className="font-semibold">{document.label}</span>
                      <span
                        id={document.arriving ? `project-document-${document.documentId}-arriving` : undefined}
                        className="text-body-sm text-text-secondary"
                      >
                        {document.arriving
                          ? "Arriving"
                          : document.updatedAtLabel ? `Updated ${document.updatedAtLabel}` : "Not saved yet"}
                      </span>
                    </button>
                    {!readOnly ? (
                      <BusyButton
                        type="button"
                        onClick={() => runtime.deleteDocument(document.documentId)}
                        busy={document.isDeleting}
                        aria-label={`Delete ${document.label}`}
                        className="ghost-button interactive-fold min-h-[var(--control-height)] self-stretch bg-surface px-sm py-xs text-label-sm font-bold text-text-secondary disabled:cursor-wait disabled:opacity-70"
                      >
                        {document.isDeleting ? "Deleting" : "Delete"}
                      </BusyButton>
                    ) : null}
                  </li>
                ))}
              </ul>
            )}
            {runtime.selectionStatus ? (
              <p role="status" aria-live="polite" className="m-0 text-body-sm text-text-secondary">
                {runtime.selectionStatus}
              </p>
            ) : null}
          </section>

          {runtime.activeDocumentId && editorSurface ? (
            editorSurface
          ) : (
            <section
              className="paper-card grid gap-sm p-md"
              aria-labelledby="project-documents-editor-heading"
            >
              <h3 id="project-documents-editor-heading" className="m-0 font-serif text-heading-3 tracking-heading">
                Document editor
              </h3>
              <p className="m-0 text-body-sm text-text-secondary">
                {runtime.selectionStatus ?? "Select a document from the list to open it."}
              </p>
            </section>
          )}
        </div>
      )}
    </section>
  );
};
