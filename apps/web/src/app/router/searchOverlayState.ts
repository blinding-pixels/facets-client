import { useEffect } from "react";
import { focusNextFrame } from "../../ui/deferredFocus";

const isEditableEventTarget = (target: EventTarget | null): target is HTMLElement => {
  if (!(target instanceof HTMLElement)) {
    return false;
  }

  return (
    target.isContentEditable ||
    target.tagName === "INPUT" ||
    target.tagName === "TEXTAREA" ||
    target.tagName === "SELECT"
  );
};

const isModalDialogOpen = (): boolean =>
  document.querySelector('[role="dialog"][aria-modal="true"]') !== null;

export const restoreSearchTriggerFocus = () => {
  focusNextFrame(() => document.querySelector<HTMLElement>("[data-shell-search-trigger='true']"));
};

export const closeSearchOverlay = (setSearchOpen: (open: boolean) => void) => {
  setSearchOpen(false);
  restoreSearchTriggerFocus();
};

export const useSearchOverlayHotkey = (onOpen: () => void) => {
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (isEditableEventTarget(event.target) || isModalDialogOpen()) {
        return;
      }

      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        onOpen();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [onOpen]);
};
