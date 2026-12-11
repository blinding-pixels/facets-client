import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import { CaretUp } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import type { ProjectDocumentRuntime } from "../../types";
import { DocumentCommentComposer } from "../DocumentCommentComposer";
import { DocumentCommentsRail } from "../DocumentCommentsRail";
import { DocumentEditor } from "../DocumentEditor";
import { DocumentToolbar } from "../DocumentToolbar";
import { ExportImagesPrompt } from "../ExportImagesPrompt";
import { FileEmbedViewer } from "../FileEmbedViewer";
import { RemovedFileEmbedPrompt } from "../RemovedFileEmbedPrompt";
import {
  DOCUMENT_SAVE_CONFIRMED_MESSAGE,
  useDocumentSaveStatusMessage
} from "../../runtime/documentSaveStatusMessage";

interface ProjectDocumentSurfaceProps {
  closed?: boolean;
  readOnly?: boolean;
  runtime: ProjectDocumentRuntime;
  palette?: { open: boolean; setOpen: (open: boolean) => void };
}

export const ProjectDocumentSurface = ({ closed = false, readOnly = false, runtime, palette }: ProjectDocumentSurfaceProps) => {
  const measurementRef = useReadMeasurementCommit(["large_document"], runtime.status === "ready");
  const [dismissed, setDismissed] = useState(false);
  const toolbarDismissed = palette ? !palette.open : dismissed;
  const setToolbarDismissed = (value: boolean) => (palette ? palette.setOpen(!value) : setDismissed(value));
  const [toolbarStatus, setToolbarStatus] = useState<string | null>(null);
  const dockRef = useRef<HTMLDivElement | null>(null);
  const restoreButtonRef = useRef<HTMLButtonElement | null>(null);
  const statusRef = useRef<HTMLElement | null>(null);
  const saveStatusMessage = useDocumentSaveStatusMessage(runtime.saveStatusMessages);

  useEffect(() => {
    if (runtime.status !== "ready") {
      setToolbarDismissed(Boolean(palette));
      setToolbarStatus(null);
    }
  }, [runtime.status]);

  useEffect(() => {
    if (runtime.status === "unavailable") {
      statusRef.current?.focus();
    }
  }, [runtime.status]);

  useEffect(() => {
    if (toolbarDismissed) {
      restoreButtonRef.current?.focus();
      return;
    }
    if (toolbarStatus === "Document toolbar shown.") {
      dockRef.current?.focus();
    }
  }, [toolbarDismissed, toolbarStatus]);

  useEffect(() => {
    if (runtime.linkEditor.open) {
      setToolbarDismissed(false);
    }
  }, [runtime.linkEditor.open]);

  const hideToolbar = () => {
    if (runtime.linkEditor.open) {
      runtime.cancelLinkEditing();
    }
    setToolbarDismissed(true);
    setToolbarStatus("Document toolbar hidden.");
  };

  const showToolbar = () => {
    setToolbarDismissed(false);
    setToolbarStatus("Document toolbar shown.");
  };

  return (
    <section ref={measurementRef} className="grid gap-lg" aria-labelledby="project-document-heading">
      <h2 id="project-document-heading" className={palette ? "sr-only" : "m-0 font-serif text-heading-3 tracking-heading"}>
        {runtime.heading}
      </h2>

      {!closed && runtime.status === "ready" ? (
        <>
          {toolbarDismissed ? (palette ? null : (
            <button
              aria-describedby="document-toolbar-dock-status"
              aria-label="Show document toolbar"
              className="ghost-button interactive-fold sticky top-0 z-40 inline-flex min-h-[2.25rem] items-center gap-2xs justify-self-end bg-surface-highest px-sm py-xs text-body-sm font-bold text-text shadow-soft-subtle focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)]"
              onClick={showToolbar}
              ref={restoreButtonRef}
              title="Show document toolbar"
              type="button"
            >
              <CaretUp aria-hidden="true" size={16} />
              Toolbar
            </button>
          )) : (
            <div
              aria-label="Document toolbar"
              className="sticky top-0 z-40 min-w-0"
              ref={dockRef}
              role="region"
              tabIndex={-1}
            >
              <DocumentToolbar
                canAddComment={runtime.canAddComment}
                compact={Boolean(palette)}
                editable={!readOnly}
                formattingState={runtime.formattingState}
                formattingStatus={runtime.formattingStatus}
                linkEditor={runtime.linkEditor}
                fileBusy={runtime.fileBusy}
                onAddComment={runtime.openCommentComposer}
                onApplyLink={runtime.applyLink}
                onCancelLinkEditing={runtime.cancelLinkEditing}
                onDismiss={hideToolbar}
                onExport={runtime.exportDocument}
                onFormattingCommand={runtime.runFormattingCommand}
                onImportMarkdown={runtime.importMarkdown}
                onLinkHrefChange={runtime.setLinkHref}
                selectionAnchorLabel={runtime.selectionAnchorLabel}
                updatedAtLabel={runtime.updatedAtLabel}
              />
            </div>
          )}
          <p id="document-toolbar-dock-status" className="sr-only" role="status">
            {toolbarStatus ?? ""}
          </p>
          <p
            id="document-save-status"
            role="status"
            className={saveStatusMessage ? "m-0 justify-self-end text-label-sm text-text-secondary" : "sr-only"}
          >
            {saveStatusMessage ?? DOCUMENT_SAVE_CONFIRMED_MESSAGE}
          </p>
          <p
            id="document-file-status"
            role="status"
            className={runtime.fileStatus ? "m-0 justify-self-end text-label-sm text-text-secondary" : "sr-only"}
          >
            {runtime.fileStatus ?? ""}
          </p>
          <p
            id="document-character-limit-status"
            role="status"
            className={runtime.characterLimitStatus ? "m-0 justify-self-end text-label-sm text-text-secondary" : "sr-only"}
          >
            {runtime.characterLimitStatus ?? ""}
          </p>
        </>
      ) : null}

      <div className={runtime.totalComments > 0 ? "grid gap-lg xl:grid-cols-[minmax(0,2fr)_minmax(18rem,22rem)]" : "grid gap-lg"}>
        {runtime.status === "ready" ? (
          <>
            <div className="grid gap-md">
              <DocumentEditor
                bindEditorElement={runtime.bindEditorElement}
              />
              {!readOnly && runtime.composerOpen ? (
                <DocumentCommentComposer
                  anchorLabel={runtime.selectionAnchorLabel}
                  draft={runtime.commentDraft}
                  onCancel={runtime.closeCommentComposer}
                  onChange={runtime.setCommentDraft}
                  onSubmit={runtime.submitComment}
                />
              ) : null}
            </div>

            {runtime.totalComments > 0 ? (
              <DocumentCommentsRail
                commentFilter={runtime.commentFilter}
                comments={runtime.comments}
                onJumpToAnchor={runtime.focusCommentAnchor}
                onRecoverAnchor={readOnly ? undefined : runtime.recoverCommentAnchor}
                onSetFilter={runtime.setCommentFilter}
                onToggleStatus={readOnly ? undefined : runtime.toggleCommentStatus}
                openComments={runtime.openComments}
                resolvedComments={runtime.resolvedComments}
                totalComments={runtime.totalComments}
              />
            ) : null}
          </>
        ) : runtime.status === "unavailable" ? (
          <section
            className="paper-card grid gap-sm p-md"
            aria-labelledby="project-document-status-heading"
            ref={statusRef}
            tabIndex={-1}
          >
            <h3 id="project-document-status-heading" className="m-0 font-serif text-heading-3 tracking-heading">
              Document status
            </h3>
            <p role="status" className="m-0 text-body-sm text-text-secondary">
              {runtime.unavailableReason ?? "This document is unavailable."}
            </p>
          </section>
        ) : null}
      </div>
      {runtime.removedEmbed ? (
        <RemovedFileEmbedPrompt
          removed={runtime.removedEmbed}
          onKeep={runtime.keepRemovedEmbedInFiles}
          onDelete={runtime.deleteRemovedEmbed}
        />
      ) : null}
      {runtime.exportImagesPrompt ? (
        <ExportImagesPrompt prompt={runtime.exportImagesPrompt} onAnswer={runtime.answerExportImagesPrompt} />
      ) : null}
      {runtime.viewedEmbed ? (
        <FileEmbedViewer
          embed={runtime.viewedEmbed}
          onClose={runtime.closeEmbedViewer}
          onOpenInDefaultApp={runtime.openViewedEmbedInDefaultApp}
        />
      ) : null}
    </section>
  );
};
