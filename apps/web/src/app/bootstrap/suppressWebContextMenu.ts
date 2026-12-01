const editableSelector = 'input, textarea, [contenteditable="true"]';

const isEditableTarget = (target: EventTarget | null): boolean =>
  target instanceof Element && target.closest(editableSelector) !== null;

export const suppressWebContextMenu = (target: Window = window): (() => void) => {
  const handleContextMenu = (event: MouseEvent) => {
    if (!isEditableTarget(event.target)) {
      event.preventDefault();
    }
  };
  target.addEventListener("contextmenu", handleContextMenu);
  return () => target.removeEventListener("contextmenu", handleContextMenu);
};
