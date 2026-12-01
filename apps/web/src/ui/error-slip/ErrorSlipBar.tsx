import { forwardRef, useEffect, useRef, type KeyboardEvent } from "react";
import type { ErrorSlip } from "./errorSlip";

interface ErrorSlipBarProps {
  slip: ErrorSlip;
  folding: boolean;
  onAction: (run: () => void) => void;
  onDismiss: () => void;
  onFolded: () => void;
}

export const ErrorSlipBar = forwardRef<HTMLElement, ErrorSlipBarProps>(
  ({ slip, folding, onAction, onDismiss, onFolded }, ref) => {
    const sectionRef = useRef<HTMLElement | null>(null);
    useEffect(() => {
      const section = sectionRef.current;
      if (folding && section && (typeof section.getAnimations !== "function" || section.getAnimations().length === 0)) {
        onFolded();
      }
    }, [folding, onFolded]);
    const dismissOnEscape = (event: KeyboardEvent<HTMLButtonElement>) => {
      if (event.key === "Escape" && !folding) {
        event.stopPropagation();
        onDismiss();
      }
    };

    return (
      <div className="pointer-events-none fixed inset-x-0 bottom-0 z-50 flex justify-center px-lg pb-md">
        <section
          ref={(element) => {
            sectionRef.current = element;
            if (typeof ref === "function") {
              ref(element);
            } else if (ref) {
              ref.current = element;
            }
          }}
          aria-label="Error"
          data-state={folding ? "folding" : "open"}
          className="error-slip pointer-events-auto flex w-full max-w-[40rem] flex-wrap items-center gap-sm rounded-panel border border-border-muted bg-surface-highest px-md py-sm text-body-sm text-text shadow-soft"
          onAnimationEnd={(event) => {
            if (folding && event.target === event.currentTarget) {
              onFolded();
            }
          }}
        >
          <p className="m-0 min-w-0 flex-1">{slip.words}</p>
          <div className="flex items-center gap-xs">
            {slip.action ? (
              <button
                type="button"
                className="button-primary"
                disabled={folding}
                onKeyDown={dismissOnEscape}
                onClick={() => slip.action && onAction(slip.action.run)}
              >
                {slip.action.label}
              </button>
            ) : null}
            <button
              type="button"
              className="button-secondary"
              disabled={folding}
              onKeyDown={dismissOnEscape}
              onClick={onDismiss}
            >
              Dismiss
            </button>
          </div>
        </section>
      </div>
    );
  }
);

ErrorSlipBar.displayName = "ErrorSlipBar";
