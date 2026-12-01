import type { CaptureSubmitResponseDto } from "@facets/contracts";
import { captureSubmitFailure, unconfirmedCaptureShellFailure } from "../../../../platform/failures";
import { useFailureReport } from "../../../../ui/error-slip";
import { useCallback, useEffect, useRef, useState } from "react";
import type { QuickThought } from "../types";
import { QuickThoughtInput } from "../QuickThoughtInput";
import { QuickThoughtList } from "../QuickThoughtList";
import { QuickThoughtStatus } from "../QuickThoughtStatus";
import { focusIfUnmoved } from "../../../../ui/deferredFocus";

interface QuickThoughtsPanelProps {
  id: string;
  onAddThought: (text: string) => Promise<CaptureSubmitResponseDto>;
  onClose?: () => void;
  onDismissThought?: (thoughtId: string) => void;
  thoughts: QuickThought[];
}

export const QuickThoughtsPanel = ({
  id,
  onAddThought,
  onClose,
  onDismissThought,
  thoughts
}: QuickThoughtsPanelProps) => {
  const [saving, setSaving] = useState(false);
  const report = useFailureReport();
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [failureMessage, setFailureMessage] = useState<string | null>(null);
  const inputRef = useRef<HTMLTextAreaElement | null>(null);
  const inputFocusFrameRef = useRef<number | null>(null);
  const inputFocusTimerRef = useRef<number | null>(null);
  const mountedRef = useRef(true);
  const panelRef = useRef<HTMLElement | null>(null);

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

  const focusQuickThoughtInput = useCallback(() => {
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

  useEffect(() => {
    mountedRef.current = true;
    focusQuickThoughtInput();
    return () => {
      mountedRef.current = false;
      cancelPendingInputFocus();
    };
  }, [cancelPendingInputFocus, focusQuickThoughtInput]);

  const submit = async (text: string): Promise<boolean> => {
    if (saving) return false;
    setSaving(true);
    setStatusMessage(null);
    setFailureMessage(null);
    try {
      const response = await onAddThought(text);
      if (response.status !== "applied") {
        setFailureMessage(report(captureSubmitFailure(response.unavailableReason)));
        return false;
      }
      setStatusMessage(response.message);
      return true;
    } catch {
      setFailureMessage(report(unconfirmedCaptureShellFailure("capture")));
      return false;
    } finally {
      setSaving(false);
    }
  };

  const closePanel = useCallback(() => {
    cancelPendingInputFocus();
    onClose?.();
  }, [cancelPendingInputFocus, onClose]);

  useEffect(() => {
    if (!onClose) {
      return undefined;
    }

    const closeOnEscape = (event: KeyboardEvent): void => {
      const panel = panelRef.current;
      if (
        event.key !== "Escape" ||
        !panel ||
        !(event.target instanceof Node) ||
        !panel.contains(event.target)
      ) {
        return;
      }

      event.preventDefault();
      event.stopPropagation();
      closePanel();
    };

    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [closePanel, onClose]);

  return (
    <section
      ref={panelRef}
      id={id}
      role="dialog"
      aria-labelledby={`${id}-heading`}
      aria-modal="false"
      tabIndex={-1}
      className="grid w-[min(30rem,calc(100vw-2rem))] gap-md rounded-panel border border-border-muted bg-surface p-md text-text shadow-soft-subtle"
    >
      <header className="flex items-start justify-between gap-md border-b border-border-muted pb-sm">
        <div>
          <h2 id={`${id}-heading`} className="m-0 text-base">
            Quick thoughts
          </h2>
        </div>
        {onClose ? (
          <button type="button" className="focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring" aria-label="Close quick thoughts" onClick={closePanel}>
            Close
          </button>
        ) : null}
      </header>

      <QuickThoughtInput ref={inputRef} busy={saving} onSubmitThought={submit} />
      <QuickThoughtStatus failureMessage={failureMessage} statusMessage={statusMessage} />
      <QuickThoughtList thoughts={thoughts} onDismissThought={onDismissThought} />
    </section>
  );
};
