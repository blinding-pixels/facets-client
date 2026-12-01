import { forwardRef } from "react";

interface ProjectScratchPadActionProps {
  controlsId: string;
  disabled: boolean;
  onOpen: () => void;
  unavailableReason: string | null;
}

const actionClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text-secondary hover:bg-(--color-row-hover) disabled:bg-surface-low disabled:text-text-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const ProjectScratchPadAction = forwardRef<HTMLButtonElement, ProjectScratchPadActionProps>(
  ({ controlsId, disabled, onOpen, unavailableReason }, ref) => (
    <button
      ref={ref}
      type="button"
      aria-controls={disabled ? undefined : controlsId}
      aria-describedby={disabled && unavailableReason ? "project-scratch-pad-action-status" : undefined}
      aria-haspopup="dialog"
      className={actionClassName}
      disabled={disabled}
      onClick={onOpen}
    >
      Scratch Pad
    </button>
  )
);

ProjectScratchPadAction.displayName = "ProjectScratchPadAction";
