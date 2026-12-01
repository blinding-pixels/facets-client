import type { ProjectFileDeleteConfirmation } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

const documentTitles = new Intl.ListFormat("en", { type: "conjunction" });

interface DeleteFileConfirmationProps {
  confirmation: ProjectFileDeleteConfirmation;
  isDeleting: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

export const DeleteFileConfirmation = ({
  confirmation,
  isDeleting,
  onCancel,
  onConfirm
}: DeleteFileConfirmationProps) => (
  <section
    className="grid gap-sm rounded-panel border border-danger/35 bg-surface-highest p-sm"
    aria-labelledby="delete-file-confirmation-heading"
    aria-busy={isDeleting}
  >
    <h4 id="delete-file-confirmation-heading" className="m-0 text-body font-bold text-danger">
      Permanently delete {confirmation.displayName}?
    </h4>
    <p className="m-0 text-body-sm text-text-secondary">
      This deletes the file for everyone in this Space.
      {confirmation.otherAssociatedProjects.length > 0
        ? ` It's also in ${confirmation.otherAssociatedProjects.map((project) => project.name).join(", ")}.`
        : null}
      {confirmation.usedInDocumentTitles.length === 1
        ? ` This file is used in the document '${confirmation.usedInDocumentTitles[0]}', deleting it here will remove it from that document as well.`
        : null}
      {confirmation.usedInDocumentTitles.length > 1
        ? ` This file is used in the documents ${documentTitles.format(
            confirmation.usedInDocumentTitles.map((title) => `'${title}'`)
          )}, deleting it here will remove it from those documents as well.`
        : null}
    </p>
    <div className="flex flex-wrap gap-sm">
      <button
        type="button"
        onClick={onCancel}
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text"
      >
        Cancel
      </button>
      <BusyButton
        type="button"
        onClick={onConfirm}
        busy={isDeleting}
        className="min-h-[var(--control-height)] rounded-control border border-danger/35 bg-surface-highest px-sm py-xs text-danger disabled:cursor-not-allowed disabled:opacity-70"
      >
        {isDeleting ? "Deleting…" : "Continue"}
      </BusyButton>
    </div>
    <p className="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {isDeleting ? "Deleting file." : ""}
    </p>
  </section>
);
