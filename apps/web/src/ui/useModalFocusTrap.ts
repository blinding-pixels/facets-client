import { useEffect, useLayoutEffect, useState, type RefObject } from "react";

const focusableSelector = [
  "button:not([disabled])",
  "textarea:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "a[href]",
  "summary",
  "[tabindex]:not([tabindex='-1'])"
].join(",");

const openModalTraps: symbol[] = [];

interface ModalFocusTrapOptions {
  dialogRef: RefObject<HTMLElement | null>;
  initialFocusRef: RefObject<HTMLElement | null>;
  canDismiss: boolean;
  onDismiss: () => void;
}

export const useModalFocusTrap = ({
  dialogRef, initialFocusRef, canDismiss, onDismiss
}: ModalFocusTrapOptions): void => {
  const [trap] = useState(() => Symbol("modal-focus-trap"));

  useLayoutEffect(() => {
    openModalTraps.push(trap);
    return () => {
      openModalTraps.splice(openModalTraps.indexOf(trap), 1);
    };
  }, [trap]);

  useEffect(() => {
    initialFocusRef.current?.focus();
  }, [initialFocusRef]);

  useLayoutEffect(() => {
    const handleKeyDown = (event: KeyboardEvent): void => {
      if (openModalTraps.at(-1) !== trap) return;
      if (event.key === "Escape") {
        event.preventDefault();
        if (canDismiss) onDismiss();
        return;
      }
      if (event.key !== "Tab") return;

      const elements = Array.from(
        dialogRef.current?.querySelectorAll<HTMLElement>(focusableSelector) ?? []
      ).filter((element) => !element.hasAttribute("disabled") && element.getAttribute("aria-hidden") !== "true");
      const first = elements[0];
      const last = elements.at(-1);
      if (!first || !last) {
        event.preventDefault();
        dialogRef.current?.focus();
      } else if (!elements.includes(document.activeElement as HTMLElement)) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      } else if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [canDismiss, dialogRef, onDismiss, trap]);
};
