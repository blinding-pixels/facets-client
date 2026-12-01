import { useId, useRef } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";

interface RepeatDeleteDialogProps {
  kind: "event" | "task" | "reminder";
  repeats?: string | null;
  title: string;
  onCancel: () => void;
  onDelete: (onlyThisOne: boolean) => void;
}

const buttonClassName =
  "rounded-control border bg-surface px-sm py-xs font-bold hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const RepeatDeleteDialog = ({ kind, repeats, title, onCancel, onDelete }: RepeatDeleteDialogProps) => {
  const headingId = useId();
  const descriptionId = useId();
  const cancelButtonRef = useRef<HTMLButtonElement | null>(null);
  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      initialFocusRef={cancelButtonRef}
      onDismiss={onCancel}
      restoreFocusOnClose
      size="compact"
      tone="danger"
    >
      <header className="grid gap-2xs">
        <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
          Delete {title}?
        </h2>
        <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
          This {kind} repeats{repeats ? `: ${repeats}` : ""}.
        </p>
      </header>
      <div className="flex flex-wrap justify-end gap-xs">
        <button ref={cancelButtonRef} type="button" onClick={onCancel} className={`${buttonClassName} border-border-muted text-text-secondary`}>
          Cancel
        </button>
        <button type="button" onClick={() => onDelete(true)} className={`${buttonClassName} border-danger/35 text-danger`}>
          Delete only this one
        </button>
        <button type="button" onClick={() => onDelete(false)} className={`${buttonClassName} border-danger/35 text-danger`}>
          Delete all repeats
        </button>
      </div>
    </ModalDialog>
  );
};
