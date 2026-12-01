import { useId, useRef, type FormEvent } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import type { ProjectScratchPadCaptureRuntime } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { focusNextFrame } from "../../../../ui/deferredFocus";

interface ProjectScratchPadCaptureDialogProps {
  dialogId: string;
  onClose: () => void;
  runtime: ProjectScratchPadCaptureRuntime;
}

export const ProjectScratchPadCaptureDialog = ({
  dialogId,
  onClose,
  runtime
}: ProjectScratchPadCaptureDialogProps) => {
  const titleId = useId();
  const descriptionId = useId();
  const statusId = useId();
  const textareaId = useId();
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const trimmedDraft = runtime.draft.trim();
  const statusText = runtime.failureMessage ?? runtime.statusMessage ?? "";

  const handleSubmit = async (event: FormEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    const origin = document.activeElement;
    const result = await runtime.submit();
    if (result === "saved" || result === "unavailable") {
      focusNextFrame(() => textareaRef.current, origin);
    }
  };

  return (
    <ModalDialog
      id={dialogId}
      labelledBy={titleId}
      describedBy={`${descriptionId} ${statusId}`}
      initialFocusRef={textareaRef}
      onDismiss={onClose}
    >
        <header className="grid gap-2xs">
          <h2 id={titleId} className="m-0 font-serif text-heading-2 tracking-heading">
            {runtime.projectName} Scratch Pad
          </h2>
          <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
            Notes for this Project.
          </p>
        </header>

        <form className="grid gap-sm" onSubmit={handleSubmit}>
          <label className="font-bold" htmlFor={textareaId}>
            Thought
          </label>
          <textarea
            ref={textareaRef}
            id={textareaId}
            aria-label={runtime.textareaLabel}
            aria-describedby={`${descriptionId} ${statusId}`}
            rows={8}
            value={runtime.draft}
            onChange={(event) => runtime.updateDraft(event.target.value)}
            className="min-h-48 min-w-0 resize-y rounded-control border border-border-muted bg-surface-low p-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          />
          <p
            id={statusId}
            role="status"
            aria-live="polite"
            className="m-0 min-h-5 text-label-sm text-text-secondary"
          >
            {statusText}
          </p>
          <div className="flex flex-wrap justify-end gap-xs">
            <button
              type="button"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text-secondary hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              onClick={onClose}
            >
              Close
            </button>
            <BusyButton
              type="submit"
              disabled={!trimmedDraft || runtime.scope === null}
              busy={runtime.isSaving}
              className="button-primary"
            >
              {runtime.isSaving ? "Saving" : "Save to Scratch Pad"}
            </BusyButton>
          </div>
        </form>
    </ModalDialog>
  );
};
