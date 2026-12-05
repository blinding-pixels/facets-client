import { focusNextFrame } from "../../ui/deferredFocus";
import { useMenuShortcut } from "./useMenuShortcut";

const isEditableElement = (target: Element | null): boolean => {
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

export const restoreSearchTriggerFocus = () => {
  focusNextFrame(() => document.querySelector<HTMLElement>("[data-shell-search-trigger='true']"));
};

export const closeSearchOverlay = (setSearchOpen: (open: boolean) => void) => {
  setSearchOpen(false);
  restoreSearchTriggerFocus();
};

export const useSearchOverlayHotkey = (onOpen: () => void) =>
  useMenuShortcut("search", () => {
    if (!isEditableElement(document.activeElement)) onOpen();
  });
