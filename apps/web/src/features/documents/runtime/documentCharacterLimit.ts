import { Plugin } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { ySyncPluginKey } from "y-prosemirror";

export type DocumentCharacterFill = "room" | "almost-full" | "full";

const DOCUMENT_ALMOST_FULL_SHARE = 0.9;

export const documentCharacterFill = (size: number, characterLimit: number): DocumentCharacterFill => {
  if (size >= characterLimit) {
    return "full";
  }
  return size >= characterLimit * DOCUMENT_ALMOST_FULL_SHARE ? "almost-full" : "room";
};

export const documentGrowsPastCharacterLimit = (
  sizeBefore: number,
  sizeAfter: number,
  characterLimit: number
): boolean => sizeAfter > characterLimit && sizeAfter > sizeBefore;

const refuseFilesPastCharacterLimit = (
  view: EditorView,
  fileCount: number,
  characterLimit: number,
  onRefused: () => void
): boolean => {
  const size = view.state.doc.content.size;
  if (fileCount === 0 || !documentGrowsPastCharacterLimit(size, size + fileCount, characterLimit)) {
    return false;
  }
  onRefused();
  return true;
};

export const createDocumentCharacterLimitPlugin = (
  characterLimit: number,
  onRefused: () => void
): Plugin =>
  new Plugin({
    filterTransaction(transaction, state) {
      if (
        !transaction.docChanged ||
        transaction.getMeta(ySyncPluginKey)?.isChangeOrigin ||
        !documentGrowsPastCharacterLimit(state.doc.content.size, transaction.doc.content.size, characterLimit)
      ) {
        return true;
      }
      const uiEvent = transaction.getMeta("uiEvent");
      if (uiEvent === "paste" || uiEvent === "drop") {
        onRefused();
      }
      return false;
    },
    props: {
      handlePaste: (view, event) =>
        refuseFilesPastCharacterLimit(view, event.clipboardData?.files.length ?? 0, characterLimit, onRefused),
      handleDrop: (view, event) => {
        const refused = refuseFilesPastCharacterLimit(
          view,
          event.dataTransfer?.files.length ?? 0,
          characterLimit,
          onRefused
        );
        if (refused) {
          event.preventDefault();
        }
        return refused;
      }
    }
  });
