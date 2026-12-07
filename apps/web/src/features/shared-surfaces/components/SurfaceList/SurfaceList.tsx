import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { TaskScope } from "../../../../domains/task";
import { useStartCapture, type CaptureKind } from "../../../../ui/CaptureDraft";

const UNDO_MS = 6000;
const ADD_WORDS: Record<Exclude<CaptureKind, "thought">, string> = {
  task: "Add task",
  "calendar-event": "Add event",
  reminder: "Add reminder"
};
const SCOPE_WORDS: Record<TaskScope, string> = {
  relevant: "Mine",
  all: "Everyone"
};

interface SurfaceTopRowProps {
  add: Exclude<CaptureKind, "thought"> | null;
  count?: string;
  showDone?: boolean;
  onShowDone?: (shown: boolean) => void;
  scope?: TaskScope;
  onScope?: (scope: TaskScope) => void;
}

export const SurfaceTopRow = ({ add, count, showDone, onShowDone, scope, onScope }: SurfaceTopRowProps) => {
  const startCapture = useStartCapture();
  const scopeName = useId();
  return (
    <div className="flex items-center gap-sm">
      {onScope ? (
        <fieldset className="m-0 flex items-center gap-sm border-0 p-0 text-label-sm font-semibold text-text-secondary">
          <legend className="sr-only">Whose to show</legend>
          {(["relevant", "all"] as const).map((value) => (
            <label key={value} className="flex items-center gap-2xs">
              <input type="radio" name={scopeName} checked={scope === value} onChange={() => onScope(value)} />
              {SCOPE_WORDS[value]}
            </label>
          ))}
        </fieldset>
      ) : null}
      {onShowDone ? (
        <label className="flex items-center gap-2xs text-label-sm font-semibold text-text-secondary">
          <input type="checkbox" checked={showDone} onChange={(event) => onShowDone(event.target.checked)} />
          Show done
        </label>
      ) : null}
      {count ? <p className="m-0 text-label-sm font-bold text-text-secondary">{count}</p> : null}
      {add ? (
        <button
          type="button"
          className="ml-auto rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={() => startCapture(add)}
        >
          {ADD_WORDS[add]}
        </button>
      ) : null}
    </div>
  );
};

interface PendingDelete {
  key: string;
  title: string;
  commit: () => void;
}

export const useDeleteWithUndo = () => {
  const [pending, setPending] = useState<PendingDelete | null>(null);
  const pendingRef = useRef<PendingDelete | null>(null);
  const settle = useCallback((next: PendingDelete | null, commitPrevious: boolean) => {
    const previous = pendingRef.current;
    pendingRef.current = next;
    setPending(next);
    if (commitPrevious) {
      previous?.commit();
    }
  }, []);

  useEffect(() => {
    if (!pending) {
      return;
    }
    const timer = window.setTimeout(() => settle(null, true), UNDO_MS);
    return () => window.clearTimeout(timer);
  }, [pending, settle]);

  useEffect(() => () => pendingRef.current?.commit(), []);

  return {
    deletingKey: pending?.key ?? null,
    remove: (next: PendingDelete) => settle(next, true),
    slip: (
      <div
        role="status"
        aria-live="polite"
        aria-atomic="true"
        className={
          pending
            ? "fixed bottom-lg left-1/2 z-50 flex -translate-x-1/2 items-center gap-sm rounded-panel border border-border-muted bg-surface-highest px-md py-sm text-body-sm text-text shadow-soft"
            : "sr-only"
        }
      >
        {pending ? (
          <>
            <span>Deleted {pending.title}.</span>
            <button
              type="button"
              className="rounded-control px-xs font-bold text-text underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              onClick={() => settle(null, false)}
            >
              Undo
            </button>
          </>
        ) : null}
      </div>
    )
  };
};
