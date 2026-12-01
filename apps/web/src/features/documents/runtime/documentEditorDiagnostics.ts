import type { EditorView } from "prosemirror-view";
import {
  diagnosticsAreCompiled,
  reportDiagnosticEvent,
  type DocumentEditorDiagnosticStatus,
} from "../../../platform/observability";

export type DocumentEditorCheckpoint = "host-confirmed" | "host-refresh-before" | "host-refresh-after";
type EditorObservation = DocumentEditorCheckpoint | "mounted" | "destroyed" | "local-before" | "local-after"
  | "history-before" | "history-after" | "selection-before" | "selection-after"
  | "binding-before" | "binding-after" | "insert-before" | "delete-before" | "other-input-before"
  | "input" | "settled" | "selection-dom" | "navigation-before" | "select-all-before" | "focus";

const documentEditorSelectionStatus = (view: EditorView): DocumentEditorDiagnosticStatus => {
  if (!view.hasFocus()) return "unfocused";
  const selection = view.dom.ownerDocument.getSelection();
  if (!selection?.anchorNode || !selection.focusNode) return "dom-missing";
  if (!view.dom.contains(selection.anchorNode) || !view.dom.contains(selection.focusNode)) return "dom-outside";
  const anchor = view.posAtDOM(selection.anchorNode, selection.anchorOffset);
  const head = view.posAtDOM(selection.focusNode, selection.focusOffset);
  if (anchor !== view.state.selection.anchor || head !== view.state.selection.head) return "selection-diverged";
  if (!view.state.selection.empty) return "aligned-range";
  return view.state.selection.from === 1 ? "aligned-start" : "aligned-away";
};

export const observeDocumentEditor = (view: EditorView) => {
  let reported = false;
  let disposed = false;
  let settledTimer: ReturnType<typeof setTimeout> | null = null;

  const observe: (phase: EditorObservation) => void = () => {
    if (!diagnosticsAreCompiled() || disposed || reported) return;
    let status: DocumentEditorDiagnosticStatus;
    try {
      status = documentEditorSelectionStatus(view);
    } catch {
      status = "inspection-failed";
    }
    if (status !== "selection-diverged" && status !== "inspection-failed") return;
    reported = true;
    void reportDiagnosticEvent({
      kind: "web.editor.observation",
      correlationId: "",
      scopeKind: "project",
      messageCode: "document-editor-selection-fault",
      status,
      errorCategory: status === "selection-diverged" ? "editor-selection-diverged" : "editor-selection-inspection-failed",
    });
  };
  const settle = () => {
    if (!diagnosticsAreCompiled() || disposed || reported || settledTimer !== null) return;
    settledTimer = setTimeout(() => {
      settledTimer = null;
      observe("settled");
    }, 0);
  };
  const beforeInput = (event: Event) => {
    if (!diagnosticsAreCompiled()) return;
    const kind = (event as InputEvent).inputType;
    observe(kind.startsWith("insert") ? "insert-before" : kind.startsWith("delete") ? "delete-before" : "other-input-before");
    settle();
  };
  const input = () => { observe("input"); settle(); };
  const selectionChanged = () => {
    if (diagnosticsAreCompiled() && view.hasFocus()) { observe("selection-dom"); settle(); }
  };
  const keydown = (event: KeyboardEvent) => {
    if (!diagnosticsAreCompiled()) return;
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "a") observe("select-all-before");
    else if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) observe("navigation-before");
    else return;
    settle();
  };
  const focus = () => { observe("focus"); settle(); };
  view.dom.addEventListener("beforeinput", beforeInput, true);
  view.dom.addEventListener("input", input);
  view.dom.addEventListener("keydown", keydown, true);
  view.dom.addEventListener("focus", focus);
  view.dom.ownerDocument.addEventListener("selectionchange", selectionChanged);
  observe("mounted");
  return {
    observe,
    destroy() {
      observe("destroyed");
      disposed = true;
      if (settledTimer !== null) clearTimeout(settledTimer);
      view.dom.removeEventListener("beforeinput", beforeInput, true);
      view.dom.removeEventListener("input", input);
      view.dom.removeEventListener("keydown", keydown, true);
      view.dom.removeEventListener("focus", focus);
      view.dom.ownerDocument.removeEventListener("selectionchange", selectionChanged);
    },
  };
};
