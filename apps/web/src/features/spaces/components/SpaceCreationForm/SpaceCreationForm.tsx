import { useEffect, useRef, useState, type FormEvent } from "react";
import type { SpaceProjectMutationViewResult } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { focusNextFrame } from "../../../../ui/deferredFocus";

interface SpaceCreationFormProps {
  createRequestId?: number;
  onCreateSpace: (name: string) => Promise<SpaceProjectMutationViewResult>;
}

const actionClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-not-allowed disabled:opacity-70";

export const SpaceCreationForm = ({ createRequestId = 0, onCreateSpace }: SpaceCreationFormProps) => {
  const [draftName, setDraftName] = useState("");
  const [isOpen, setIsOpen] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const mountedRef = useRef(true);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!isOpen) {
      return;
    }

    focusNextFrame(() => inputRef.current);
  }, [isOpen]);

  useEffect(() => {
    if (createRequestId <= 0) {
      return;
    }

    setIsOpen(true);
    setStatusMessage(null);
  }, [createRequestId]);

  const closeForm = () => {
    setIsOpen(false);
    setDraftName("");
    setStatusMessage(null);
    focusNextFrame(() => triggerRef.current);
  };

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const name = draftName.trim();
    if (!name) {
      setStatusMessage("Space name is required.");
      inputRef.current?.focus();
      return;
    }

    setIsSubmitting(true);
    setStatusMessage("Creating Space…");
    try {
      const result = await onCreateSpace(name);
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
      <button ref={triggerRef} type="button" className={actionClassName} onClick={() => setIsOpen(true)}>
        New Space
      </button>
    );
  }

  return (
    <form
      className="grid min-w-[18rem] gap-xs rounded-panel border border-border-muted bg-surface-container p-sm"
      aria-busy={isSubmitting}
      aria-describedby="space-creation-status"
      onSubmit={submit}
    >
      <label htmlFor="space-creation-name" className="text-label-sm font-bold text-text-secondary">
        Space name
      </label>
      <input
        ref={inputRef}
        id="space-creation-name"
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        readOnly={isSubmitting}
        value={draftName}
        onChange={(event) => {
          setDraftName(event.target.value);
          setStatusMessage(null);
        }}
      />
      <div className="flex flex-wrap justify-end gap-xs">
        <button type="button" className={actionClassName} disabled={isSubmitting} onClick={closeForm}>
          Cancel
        </button>
        <BusyButton type="submit" className={actionClassName} busy={isSubmitting}>
          {isSubmitting ? "Creating…" : "Create Space"}
        </BusyButton>
      </div>
      <p id="space-creation-status" className="m-0 text-label-sm text-text-secondary" role="status" aria-live="polite">
        {statusMessage ?? (draftName.trim() ? null : "Enter a Space name before creating it.")}
      </p>
    </form>
  );
};
