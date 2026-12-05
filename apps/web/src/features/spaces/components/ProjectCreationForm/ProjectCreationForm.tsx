import { useCallback, useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import type { SpaceProjectMutationViewResult } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { focusIfUnmoved } from "../../../../ui/deferredFocus";

interface ProjectCreationFormProps {
  firstProject: boolean;
  onCreateProject: (name: string, pinned: boolean) => Promise<SpaceProjectMutationViewResult>;
  onOpenRequestConsumed?: () => void;
  openRequested?: boolean;
}

const actionClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-not-allowed disabled:opacity-70";
const formId = "project-creation-form";
const inputId = "project-creation-name";
const statusId = "project-creation-status";

export const ProjectCreationForm = ({
  firstProject,
  onCreateProject,
  onOpenRequestConsumed,
  openRequested
}: ProjectCreationFormProps) => {
  const [draftName, setDraftName] = useState("");
  const [isOpen, setIsOpen] = useState(false);
  const [pinned, setPinned] = useState(firstProject);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const inputFocusFrameRef = useRef<number | null>(null);
  const inputFocusTimerRef = useRef<number | null>(null);
  const mountedRef = useRef(true);
  const restoreTriggerFocusRef = useRef(false);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  const cancelPendingInputFocus = useCallback(() => {
    if (inputFocusFrameRef.current !== null) {
      window.cancelAnimationFrame(inputFocusFrameRef.current);
      inputFocusFrameRef.current = null;
    }
    if (inputFocusTimerRef.current !== null) {
      window.clearTimeout(inputFocusTimerRef.current);
      inputFocusTimerRef.current = null;
    }
  }, []);

  const focusProjectNameInput = useCallback(() => {
    cancelPendingInputFocus();
    const origin = document.activeElement;
    inputFocusFrameRef.current = window.requestAnimationFrame(() => {
      inputFocusFrameRef.current = null;
      inputFocusTimerRef.current = window.setTimeout(() => {
        inputFocusTimerRef.current = null;
        if (mountedRef.current) {
          focusIfUnmoved(origin, inputRef.current, { preventScroll: true });
        }
      }, 0);
    });
  }, [cancelPendingInputFocus]);

  const openForm = useCallback(() => {
    setIsOpen(true);
    setPinned(firstProject);
    setStatusMessage("Project name field ready.");
    focusProjectNameInput();
  }, [firstProject, focusProjectNameInput]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      cancelPendingInputFocus();
    };
  }, [cancelPendingInputFocus]);

  useEffect(() => {
    if (!isOpen) {
      return;
    }

    focusProjectNameInput();
  }, [focusProjectNameInput, isOpen]);

  useEffect(() => {
    if (isOpen || !restoreTriggerFocusRef.current) {
      return;
    }

    restoreTriggerFocusRef.current = false;
    const origin = document.activeElement;
    window.setTimeout(() => focusIfUnmoved(origin, triggerRef.current), 0);
  }, [isOpen]);

  useEffect(() => {
    if (!openRequested) {
      return;
    }

    openForm();
    onOpenRequestConsumed?.();
  }, [onOpenRequestConsumed, openForm, openRequested]);

  const closeForm = () => {
    cancelPendingInputFocus();
    restoreTriggerFocusRef.current = true;
    setIsOpen(false);
    setDraftName("");
    setStatusMessage(null);
  };

  const closeFormOnEscape = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== "Escape") {
      return;
    }

    event.preventDefault();
    event.stopPropagation();
    closeForm();
  };

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const name = draftName.trim();
    if (!name) {
      setStatusMessage("Project name is required.");
      inputRef.current?.focus();
      return;
    }

    setIsSubmitting(true);
    setStatusMessage("Creating Project…");
    try {
      const result = await onCreateProject(name, pinned);
      if (mountedRef.current) {
        setStatusMessage(result.message);
      }
    } finally {
      if (mountedRef.current) {
        setIsSubmitting(false);
      }
    }
  };

  if (!isOpen) {
    return (
      <button
        ref={triggerRef}
        type="button"
        aria-controls={formId}
        aria-expanded="false"
        className={actionClassName}
        onClick={openForm}
      >
        New Project
      </button>
    );
  }

  return (
    <form
      id={formId}
      className="grid min-w-[18rem] gap-xs rounded-panel border border-border-muted bg-surface-container p-sm"
      aria-busy={isSubmitting}
      aria-describedby={statusId}
      onSubmit={submit}
    >
      <label htmlFor={inputId} className="text-label-sm font-bold text-text-secondary">
        Project name
      </label>
      <input
        ref={inputRef}
        id={inputId}
        aria-describedby={statusId}
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        readOnly={isSubmitting}
        value={draftName}
        onChange={(event) => {
          setDraftName(event.target.value);
          setStatusMessage(null);
        }}
        onKeyDown={closeFormOnEscape}
      />
      <label className="flex items-center gap-xs text-body-sm text-text">
        <input
          type="checkbox"
          checked={pinned}
          disabled={isSubmitting}
          onChange={(event) => setPinned(event.target.checked)}
          onKeyDown={closeFormOnEscape}
        />
        Pin this Project
      </label>
      <div className="flex flex-wrap justify-end gap-xs">
        <button
          type="button"
          className={actionClassName}
          disabled={isSubmitting}
          onClick={closeForm}
          onKeyDown={closeFormOnEscape}
        >
          Cancel
        </button>
        <BusyButton
          type="submit"
          className={actionClassName}
          busy={isSubmitting}
          onKeyDown={closeFormOnEscape}
        >
          {isSubmitting ? "Creating…" : "Create Project"}
        </BusyButton>
      </div>
      <p id={statusId} className="m-0 text-label-sm text-text-secondary" role="status" aria-live="polite">
        {statusMessage ?? (draftName.trim() ? null : "Enter a Project name before creating it.")}
      </p>
    </form>
  );
};
