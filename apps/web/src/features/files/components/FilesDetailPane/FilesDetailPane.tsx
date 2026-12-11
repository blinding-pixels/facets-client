import { useState } from "react";
import type { FilesFileActionDto } from "@facets/contracts";
import type { ProjectFilesRuntime } from "../../types";
import { DeleteFileConfirmation } from "../DeleteFileConfirmation";
import { FileShareLinks } from "../FileShareLinks";
import { FileProjectTags } from "../FileProjectTags";
import { RemoveFromProjectButton } from "../RemoveFromProjectButton";
import { devicePlatform } from "../../../../platform/shell";
import { BusyButton } from "../../../../ui/BusyButton";

interface FilesDetailPaneProps {
  closed?: boolean;
  readOnly?: boolean;
  runtime: Pick<
    ProjectFilesRuntime,
    | "selectedFile"
    | "shareContext"
    | "preview"
    | "deleteConfirmation"
    | "isMaterializing"
    | "isOpeningExternally"
    | "isExporting"
    | "isDeleting"
    | "isPreparingDelete"
    | "isAssociatingWithProject"
    | "isRemovingFromProject"
    | "isWithdrawingUpload"
    | "actionStatus"
    | "scope"
    | "materializeSelectedFile"
    | "openSelectedFileExternally"
    | "exportSelectedFile"
    | "associateSelectedFileWithProject"
    | "removeSelectedFileFromProject"
    | "prepareDeleteSelectedFile"
    | "cancelDeleteConfirmation"
    | "deleteSelectedFile"
    | "withdrawSelectedUpload"
  >;
}

export const FilesDetailPane = ({ closed = false, readOnly = false, runtime }: FilesDetailPaneProps) => {
  const selectedFile = runtime.selectedFile;
  const [projectIdDraft, setProjectIdDraft] = useState("");
  const permits = (action: FilesFileActionDto) =>
    selectedFile !== null && selectedFile.permittedActions.includes(action);
  const canAssociateProject = permits("add-to-project") && projectIdDraft.trim().length > 0;

  return (
    <section
      className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby="project-files-detail-heading"
    >
      <div className="grid gap-2xs">
        <h3 id="project-files-detail-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          {selectedFile ? selectedFile.displayName : "File details"}
        </h3>
      </div>

      {selectedFile ? (
        <>
          <dl className="m-0 grid gap-sm text-body-sm text-text-secondary">
            <div className="grid gap-2xs">
              <dt className="font-semibold text-text">Size</dt>
              <dd className="m-0">{selectedFile.plaintextSizeLabel}</dd>
            </div>
            <div className="grid gap-2xs">
              <dt className="font-semibold text-text">Storage</dt>
              <dd className="m-0">{selectedFile.materializationLabel}</dd>
            </div>
            <div className="grid gap-2xs">
              <dt className="font-semibold text-text">Upload</dt>
              <dd className="m-0">{selectedFile.uploadLabel}</dd>
            </div>
            <div className="grid gap-2xs">
              <dt className="font-semibold text-text">Media type</dt>
              <dd className="m-0">{selectedFile.declaredMediaType ?? selectedFile.extensionHint ?? "Unknown"}</dd>
            </div>
            <div className="grid gap-2xs">
              <dt className="font-semibold text-text">Updated</dt>
              <dd className="m-0">{selectedFile.updatedAtLabel}</dd>
            </div>
          </dl>

          <div className="grid gap-2xs">
            <p className="m-0 text-label-sm font-bold text-text-secondary">Opening</p>
            <p className="m-0 text-body-sm text-text-secondary" role="status" aria-live="polite">
              {runtime.preview.status === "loading"
                ? ""
                : runtime.preview.status === "unavailable"
                  ? runtime.preview.unavailableReason ?? "This file can't be opened right now."
                  : runtime.preview.status === "ready"
                    ? previewDispositionCopy(runtime.preview.previewDisposition, runtime.preview.quarantineRequired)
                    : ""}
            </p>
          </div>
          <FileProjectTags associatedProjects={selectedFile.associatedProjects} />

          {!readOnly && permits("add-to-project") ? <form
            className="grid gap-xs"
            onSubmit={(event) => {
              event.preventDefault();
              const projectId = projectIdDraft.trim();
              if (!projectId) {
                return;
              }
              void runtime.associateSelectedFileWithProject(projectId);
            }}
          >
            <label className="grid gap-2xs text-body-sm text-text-secondary">
              <span className="font-semibold text-text">Add to Project</span>
              <input
                type="text"
                value={projectIdDraft}
                onChange={(event) => {
                  setProjectIdDraft(event.currentTarget.value);
                }}
                placeholder="Project ID"
                readOnly={runtime.isAssociatingWithProject}
                className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
              />
            </label>
            <BusyButton
              type="submit"
              disabled={!canAssociateProject}
              busy={runtime.isAssociatingWithProject}
              className="w-fit min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
            >
              {runtime.isAssociatingWithProject ? "Adding…" : "Add"}
            </BusyButton>
          </form> : null}

          {!closed ? <div className="flex flex-wrap gap-sm">
            <BusyButton
              type="button"
              onClick={() => {
                void runtime.materializeSelectedFile();
              }}
              busy={runtime.isMaterializing}
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
            >
              {runtime.isMaterializing ? "Downloading…" : `Download to ${devicePlatform.thisDevice}`}
            </BusyButton>
            <BusyButton
              type="button"
              onClick={() => {
                void runtime.openSelectedFileExternally();
              }}
              disabled={!runtime.preview.openExternallyAllowed}
              busy={runtime.isOpeningExternally}
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
            >
              {runtime.isOpeningExternally ? "Opening…" : "Open externally"}
            </BusyButton>
            <BusyButton
              type="button"
              onClick={() => {
                void runtime.exportSelectedFile();
              }}
              disabled={!runtime.preview.exportAllowed}
              busy={runtime.isExporting}
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
            >
              {runtime.isExporting ? "Exporting…" : "Export"}
            </BusyButton>
            {runtime.scope === "project" && permits("remove-from-project") ? (
              <RemoveFromProjectButton
                isRemoving={runtime.isRemovingFromProject}
                onRemove={() => {
                  void runtime.removeSelectedFileFromProject();
                }}
              />
            ) : null}
            {permits("withdraw-upload") ? (
              <BusyButton
                type="button"
                onClick={() => {
                  void runtime.withdrawSelectedUpload();
                }}
                busy={runtime.isWithdrawingUpload}
                className="min-h-[var(--control-height)] rounded-control border border-danger/35 bg-surface-highest px-sm py-xs text-danger disabled:cursor-not-allowed disabled:opacity-70"
              >
                {runtime.isWithdrawingUpload ? "Withdrawing…" : "Withdraw upload"}
              </BusyButton>
            ) : null}
            {permits("delete-permanently") ? (
              <BusyButton
                type="button"
                onClick={() => {
                  void runtime.prepareDeleteSelectedFile();
                }}
                busy={runtime.isDeleting || runtime.isPreparingDelete}
                className="min-h-[var(--control-height)] rounded-control border border-danger/35 bg-surface-highest px-sm py-xs text-danger disabled:cursor-not-allowed disabled:opacity-70"
              >
                {runtime.isPreparingDelete
                  ? "Preparing delete…"
                  : selectedFile.uploadState === "durable"
                    ? "Delete file permanently"
                    : "Delete failed upload"}
              </BusyButton>
            ) : null}
          </div> : null}
          {!closed && runtime.shareContext && selectedFile.uploadState === "durable" ? (
            <FileShareLinks
              key={selectedFile.fileId}
              context={runtime.shareContext}
              fileId={selectedFile.fileId}
              canShare={!readOnly && permits("share-link")}
              viewOffered={permits("share-view")}
            />
          ) : null}
          {!readOnly && runtime.deleteConfirmation && runtime.deleteConfirmation.fileId === selectedFile.fileId ? (
            <DeleteFileConfirmation
              confirmation={runtime.deleteConfirmation}
              isDeleting={runtime.isDeleting}
              onCancel={runtime.cancelDeleteConfirmation}
              onConfirm={() => {
                void runtime.deleteSelectedFile();
              }}
            />
          ) : null}
        </>
      ) : (
        <p role="status" className="m-0 text-body-sm text-text-secondary">
          Select a file to see its details.
        </p>
      )}

      <p role="status" aria-live="polite" aria-atomic="true" className="m-0 text-body-sm text-text-secondary">
        {runtime.actionStatus ?? ""}
      </p>
    </section>
  );
};

const previewDispositionCopy = (
  disposition: string | null | undefined,
  checkBeforeOpening: boolean | null | undefined
): string => {
  const base =
    disposition === "in-app"
      ? "Opens in Facets."
      : disposition === "blocked"
        ? "This file type can't be opened from Facets."
        : "Opens in another app.";
  return checkBeforeOpening ? `${base} Check it before opening.` : base;
};
