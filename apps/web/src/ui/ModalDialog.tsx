import { useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";
import { useErrorSlipHost } from "./error-slip";
import { useModalFocusTrap } from "./useModalFocusTrap";

type ModalDialogSize = "compact" | "standard" | "wide";

interface ModalDialogProps {
  busy?: boolean;
  canDismiss?: boolean;
  children: ReactNode;
  describedBy?: string;
  id?: string;
  initialFocusRef: RefObject<HTMLElement | null>;
  labelledBy: string;
  onDismiss: () => void;
  placement?: "center" | "top";
  restoreFocusOnClose?: boolean;
  size?: ModalDialogSize;
  tone?: "default" | "danger";
}

const sizeClassNames: Record<ModalDialogSize, string> = {
  compact: "w-[min(36rem,calc(100vw-var(--space-2xl)))]",
  standard: "w-[min(42rem,calc(100vw-var(--space-2xl)))]",
  wide: "max-h-[calc(100vh-var(--space-2xl))] w-[min(64rem,calc(100vw-var(--space-2xl)))]"
};

const placementClassNames = {
  center: "place-items-center p-lg",
  top: "content-start justify-items-center p-xl"
};

export const ModalDialog = ({
  busy,
  canDismiss = true,
  children,
  describedBy,
  id,
  initialFocusRef,
  labelledBy,
  onDismiss,
  placement = "center",
  restoreFocusOnClose = false,
  size = "standard",
  tone = "default"
}: ModalDialogProps) => {
  const dialogRef = useRef<HTMLDivElement | null>(null);

  useLayoutEffect(() => {
    if (!restoreFocusOnClose) {
      return;
    }
    const previouslyFocused = document.activeElement;
    return () => {
      if (previouslyFocused instanceof HTMLElement && previouslyFocused.isConnected) {
        previouslyFocused.focus();
      }
    };
  }, [restoreFocusOnClose]);

  useModalFocusTrap({ dialogRef, initialFocusRef, canDismiss, onDismiss });
  useErrorSlipHost(dialogRef);

  return (
    <div className={`fixed inset-0 z-50 grid bg-black/40 ${placementClassNames[placement]}`}>
      <div
        ref={dialogRef}
        id={id}
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
        aria-busy={busy}
        tabIndex={-1}
        className={`grid gap-md rounded-panel border bg-surface p-lg shadow-soft ${tone === "danger" ? "border-danger/35" : "border-border-muted"} ${sizeClassNames[size]}`}
      >
        {children}
      </div>
    </div>
  );
};
