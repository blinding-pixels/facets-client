import { chainCommands, lift, setBlockType, toggleMark, wrapIn } from "prosemirror-commands";
import { keymap } from "prosemirror-keymap";
import { type Mark, type MarkType, type Node as ProseMirrorNode, type NodeType } from "prosemirror-model";
import type { Command, EditorState, Plugin, SelectionBookmark } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { redoCommand, undoCommand } from "y-prosemirror";
import { liftListItem, sinkListItem, splitListItem, wrapInList } from "prosemirror-schema-list";
import { clampHeadingLevel, documentSchema } from "./schema";
import { normalizeSafeLinkHref } from "./links";

export { normalizeSafeLinkHref } from "./links";

export type DocumentFormattingCommandId =
  | "undo"
  | "redo"
  | "paragraph"
  | "heading1"
  | "heading2"
  | "heading3"
  | "bold"
  | "italic"
  | "inlineCode"
  | "link"
  | "bulletList"
  | "orderedList"
  | "blockquote"
  | "codeBlock";

export type DocumentBlockStyle =
  | "paragraph"
  | "heading1"
  | "heading2"
  | "heading3"
  | "blockquote"
  | "bulletList"
  | "orderedList"
  | "codeBlock"
  | "mixed";

export interface DocumentFormattingControlState {
  active: boolean;
  enabled: boolean;
  unavailableReason: string | null;
}

export type DocumentFormattingControls = Record<DocumentFormattingCommandId, DocumentFormattingControlState>;

export interface DocumentFormattingState {
  blockStyle: DocumentBlockStyle;
  controls: DocumentFormattingControls;
  linkHref: string | null;
  selectedText: string;
}

export interface DocumentLinkRequest {
  href: string;
  selectedText: string;
}

export type DocumentFormattingCommandResult =
  | { status: "applied"; message: string }
  | { status: "disabled"; message: string }
  | { status: "link-requested"; request: DocumentLinkRequest };

export type DocumentLinkApplyResult =
  | { status: "applied"; message: string }
  | { status: "denied"; message: string }
  | { status: "disabled"; message: string };

export const createUnavailableDocumentFormattingState = (
  unavailableReason = "The document editor is unavailable."
): DocumentFormattingState => ({
  blockStyle: "paragraph",
  controls: createFormattingCommandIds().reduce<DocumentFormattingControls>((controls, commandId) => {
    controls[commandId] = { active: false, enabled: false, unavailableReason };
    return controls;
  }, {} as DocumentFormattingControls),
  linkHref: null,
  selectedText: ""
});

export const documentFormattingStatesEqual = (
  left: DocumentFormattingState,
  right: DocumentFormattingState
): boolean => {
  if (
    left.blockStyle !== right.blockStyle ||
    left.linkHref !== right.linkHref ||
    left.selectedText !== right.selectedText
  ) {
    return false;
  }

  return createFormattingCommandIds().every((commandId) => {
    const leftControl = left.controls[commandId];
    const rightControl = right.controls[commandId];
    return (
      leftControl.active === rightControl.active &&
      leftControl.enabled === rightControl.enabled &&
      leftControl.unavailableReason === rightControl.unavailableReason
    );
  });
};

export class DocumentFormattingController {
  private selectionBookmark: SelectionBookmark | null = null;

  constructor(
    private readonly viewProvider: () => EditorView | null,
    private readonly onLinkRequest: (request: DocumentLinkRequest) => void
  ) {}

  captureSelection(state?: EditorState): void {
    const view = this.viewProvider();
    this.selectionBookmark = (state ?? view?.state)?.selection.getBookmark() ?? this.selectionBookmark;
  }

  createState(): DocumentFormattingState {
    const view = this.viewProvider();
    return view ? createDocumentFormattingState(view) : createUnavailableDocumentFormattingState();
  }

  runCommand(commandId: DocumentFormattingCommandId): DocumentFormattingCommandResult {
    const view = this.viewProvider();
    if (!view) {
      return { status: "disabled", message: "The document editor is unavailable." };
    }

    this.restoreSelection(view);
    if (commandId === "link") {
      const request = createLinkRequest(view.state);
      if (!request) {
        return { status: "disabled", message: "Select text before adding a link." };
      }
      this.captureSelection(view.state);
      this.onLinkRequest(request);
      return { status: "link-requested", request };
    }

    const command = formattingCommand(commandId);
    if (!command(view.state, undefined, view)) {
      return { status: "disabled", message: formattingDisabledMessage(commandId) };
    }

    command(view.state, view.dispatch, view);
    this.captureSelection(view.state);
    return { status: "applied", message: formattingAppliedMessage(commandId) };
  }

  requestLinkFromShortcut(): boolean {
    const result = this.runCommand("link");
    return result.status === "link-requested";
  }

  applyLink(href: string): DocumentLinkApplyResult {
    const view = this.viewProvider();
    if (!view) {
      return { status: "disabled", message: "The document editor is unavailable." };
    }

    const normalized = normalizeSafeLinkHref(href);
    if (!normalized) {
      return { status: "denied", message: "This link couldn't be added. Start it with https:// or mailto:." };
    }

    this.restoreSelection(view);
    if (view.state.selection.empty) {
      return { status: "disabled", message: "Select text before adding a link." };
    }

    const linkMark = documentSchema.marks.link;
    const tr = view.state.tr
      .removeMark(view.state.selection.from, view.state.selection.to, linkMark)
      .addMark(view.state.selection.from, view.state.selection.to, linkMark.create({ href: normalized, title: null }));
    view.dispatch(tr.scrollIntoView());
    this.captureSelection(view.state);
    return { status: "applied", message: "Link applied." };
  }

  restoreCapturedSelection(): void {
    const view = this.viewProvider();
    if (view) {
      this.restoreSelection(view);
    }
  }

  createKeymapPlugin(): Plugin {
    return keymap({
      Enter: splitListItem(documentSchema.nodes.list_item),
      "Mod-]": sinkListItem(documentSchema.nodes.list_item),
      "Mod-[": liftListItem(documentSchema.nodes.list_item),
      "Mod-b": formattingCommand("bold"),
      "Mod-i": formattingCommand("italic"),
      "Mod-k": () => this.requestLinkFromShortcut(),
      "Mod-`": formattingCommand("inlineCode"),
      "Mod-Alt-0": formattingCommand("paragraph"),
      "Mod-Alt-1": formattingCommand("heading1"),
      "Mod-Alt-2": formattingCommand("heading2"),
      "Mod-Alt-3": formattingCommand("heading3"),
      "Mod-Shift-7": formattingCommand("orderedList"),
      "Mod-Shift-8": formattingCommand("bulletList"),
      "Mod-z": undoCommand,
      "Mod-y": redoCommand,
      "Mod-Shift-z": redoCommand
    });
  }

  private restoreSelection(view: EditorView): void {
    if (!this.selectionBookmark || !view.state.selection.empty) {
      return;
    }

    try {
      const selection = this.selectionBookmark.resolve(view.state.doc);
      if (!selection.eq(view.state.selection)) {
        view.dispatch(view.state.tr.setSelection(selection));
      }
    } catch {
      this.selectionBookmark = view.state.selection.getBookmark();
    }
  }
}

export const createDocumentFormattingState = (view: EditorView): DocumentFormattingState => {
  const state = view.state;
  const selectedText = selectedTextFromState(state);
  const linkHref = selectedLinkHref(state);
  const controls = createFormattingCommandIds().reduce<DocumentFormattingControls>((nextControls, commandId) => {
    const enabled = commandEnabled(state, commandId, view);
    nextControls[commandId] = {
      active: commandActive(state, commandId),
      enabled,
      unavailableReason: enabled ? null : formattingDisabledMessage(commandId)
    };
    return nextControls;
  }, {} as DocumentFormattingControls);

  return {
    blockStyle: selectedBlockStyle(state),
    controls,
    linkHref,
    selectedText
  };
};

export const createDocumentFormattingKeymapPlugin = (
  controller: DocumentFormattingController
): Plugin => controller.createKeymapPlugin();

const createFormattingCommandIds = (): DocumentFormattingCommandId[] => [
  "undo",
  "redo",
  "paragraph",
  "heading1",
  "heading2",
  "heading3",
  "bold",
  "italic",
  "inlineCode",
  "link",
  "bulletList",
  "orderedList",
  "blockquote",
  "codeBlock"
];

const formattingCommand = (commandId: DocumentFormattingCommandId): Command => {
  switch (commandId) {
    case "undo":
      return undoCommand;
    case "redo":
      return redoCommand;
    case "paragraph":
      return setBlockType(documentSchema.nodes.paragraph);
    case "heading1":
      return setBlockType(documentSchema.nodes.heading, { level: 1 });
    case "heading2":
      return setBlockType(documentSchema.nodes.heading, { level: 2 });
    case "heading3":
      return setBlockType(documentSchema.nodes.heading, { level: 3 });
    case "bold":
      return toggleMark(documentSchema.marks.strong);
    case "italic":
      return toggleMark(documentSchema.marks.em);
    case "inlineCode":
      return toggleMark(documentSchema.marks.code);
    case "bulletList":
      return chainCommands(
        untoggleOwnWrapper("bullet_list", liftListItem(documentSchema.nodes.list_item)),
        retypeEnclosingList("ordered_list", documentSchema.nodes.bullet_list),
        wrapInList(documentSchema.nodes.bullet_list)
      );
    case "orderedList":
      return chainCommands(
        untoggleOwnWrapper("ordered_list", liftListItem(documentSchema.nodes.list_item)),
        retypeEnclosingList("bullet_list", documentSchema.nodes.ordered_list),
        wrapInList(documentSchema.nodes.ordered_list)
      );
    case "blockquote":
      return chainCommands(untoggleOwnWrapper("blockquote", lift), wrapIn(documentSchema.nodes.blockquote));
    case "codeBlock":
      return setBlockType(documentSchema.nodes.code_block, { params: "" });
    case "link":
      return (state) => !state.selection.empty;
  }
};

const untoggleOwnWrapper = (
  nodeName: "bullet_list" | "ordered_list" | "blockquote",
  untoggle: Command
): Command => (state, dispatch, view) =>
  findAncestor(state, nodeName) !== null && untoggle(state, dispatch, view);

const retypeEnclosingList = (
  currentName: "bullet_list" | "ordered_list",
  nextType: NodeType
): Command => (state, dispatch) => {
  const enclosing = findAncestor(state, currentName);
  if (!enclosing) {
    return false;
  }

  if (dispatch) {
    const attrs = nextType === documentSchema.nodes.ordered_list
      ? { order: 1, tight: enclosing.node.attrs.tight }
      : { tight: enclosing.node.attrs.tight };
    dispatch(state.tr.setNodeMarkup(enclosing.position, nextType, attrs));
  }

  return true;
};

const currentTextblock = (
  state: EditorState
): { node: ProseMirrorNode; position: number; depth: number } | null => {
  const resolved = state.selection.$from;
  for (let depth = resolved.depth; depth > 0; depth -= 1) {
    const node = resolved.node(depth);
    if (!node.isTextblock) {
      continue;
    }

    return {
      node,
      position: resolved.before(depth),
      depth
    };
  }

  return null;
};

const findAncestor = (
  state: EditorState,
  nodeName: "bullet_list" | "ordered_list" | "blockquote"
): { node: ProseMirrorNode; position: number; name: "bullet_list" | "ordered_list" | "blockquote" } | null => {
  const resolved = state.selection.$from;
  for (let depth = resolved.depth; depth > 0; depth -= 1) {
    const node = resolved.node(depth);
    if (node.type.name !== nodeName) {
      continue;
    }

    return {
      node,
      position: resolved.before(depth),
      name: nodeName
    };
  }

  return null;
};

const commandEnabled = (
  state: EditorState,
  commandId: DocumentFormattingCommandId,
  view: EditorView
): boolean => formattingCommand(commandId)(state, undefined, view);

const commandActive = (state: EditorState, commandId: DocumentFormattingCommandId): boolean => {
  switch (commandId) {
    case "bold":
      return markActive(state, documentSchema.marks.strong);
    case "italic":
      return markActive(state, documentSchema.marks.em);
    case "inlineCode":
      return markActive(state, documentSchema.marks.code);
    case "link":
      return selectedLinkHref(state) !== null;
    case "paragraph":
      return selectedBlockStyle(state) === "paragraph";
    case "heading1":
      return selectedBlockStyle(state) === "heading1";
    case "heading2":
      return selectedBlockStyle(state) === "heading2";
    case "heading3":
      return selectedBlockStyle(state) === "heading3";
    case "bulletList":
      return selectedBlockStyle(state) === "bulletList";
    case "orderedList":
      return selectedBlockStyle(state) === "orderedList";
    case "blockquote":
      return selectedBlockStyle(state) === "blockquote";
    case "codeBlock":
      return selectedBlockStyle(state) === "codeBlock";
    case "undo":
    case "redo":
      return false;
  }
};

const selectedBlockStyle = (state: EditorState): DocumentBlockStyle => {
  if (findAncestor(state, "bullet_list")) {
    return "bulletList";
  }
  if (findAncestor(state, "ordered_list")) {
    return "orderedList";
  }
  if (findAncestor(state, "blockquote")) {
    return "blockquote";
  }

  const block = currentTextblock(state);
  if (!block) {
    return "mixed";
  }

  if (block.node.type === documentSchema.nodes.heading) {
    const level = clampHeadingLevel(block.node.attrs.level);
    return level === 1 || level === 2 || level === 3 ? `heading${level}` : "mixed";
  }
  if (block.node.type === documentSchema.nodes.code_block) {
    return "codeBlock";
  }
  if (block.node.type === documentSchema.nodes.paragraph) {
    return "paragraph";
  }

  return "mixed";
};

const markActive = (state: EditorState, markType: MarkType): boolean => {
  const { empty, from, to, $from } = state.selection;
  if (empty) {
    return markType.isInSet(state.storedMarks ?? $from.marks()) !== null;
  }

  let active = false;
  state.doc.nodesBetween(from, to, (node) => {
    if (active || !node.isText) {
      return !active;
    }
    active = (markType.isInSet(node.marks) ?? null) !== null;
    return false;
  });
  return active;
};

const selectedLinkHref = (state: EditorState): string | null => {
  const mark = selectedMark(state, documentSchema.marks.link);
  const href = mark?.attrs.href;
  return typeof href === "string" ? href : null;
};

const selectedMark = (state: EditorState, markType: MarkType): Mark | null => {
  const { empty, from, to, $from } = state.selection;
  if (empty) {
    return markType.isInSet(state.storedMarks ?? $from.marks()) ?? null;
  }

  let found: Mark | null = null;
  state.doc.nodesBetween(from, to, (node) => {
    if (found || !node.isText) {
      return !found;
    }
    found = markType.isInSet(node.marks) ?? null;
    return false;
  });
  return found;
};

const createLinkRequest = (state: EditorState): DocumentLinkRequest | null => {
  if (state.selection.empty) {
    return null;
  }

  const selectedText = selectedTextFromState(state);
  if (selectedText.length === 0) {
    return null;
  }

  return {
    href: selectedLinkHref(state) ?? "",
    selectedText
  };
};

const selectedTextFromState = (state: EditorState): string =>
  state.selection.empty ? "" : state.doc.textBetween(state.selection.from, state.selection.to, " ").trim();

const formattingAppliedMessage = (commandId: DocumentFormattingCommandId): string => {
  switch (commandId) {
    case "undo":
      return "Undo applied.";
    case "redo":
      return "Redo applied.";
    case "paragraph":
      return "Paragraph style applied.";
    case "heading1":
      return "Heading 1 applied.";
    case "heading2":
      return "Heading 2 applied.";
    case "heading3":
      return "Heading 3 applied.";
    case "bold":
      return "Bold toggled.";
    case "italic":
      return "Italic toggled.";
    case "inlineCode":
      return "Inline code toggled.";
    case "bulletList":
      return "Bulleted list toggled.";
    case "orderedList":
      return "Numbered list toggled.";
    case "blockquote":
      return "Blockquote toggled.";
    case "codeBlock":
      return "Code block applied.";
    case "link":
      return "Link editor opened.";
  }
};

const formattingDisabledMessage = (commandId: DocumentFormattingCommandId): string => {
  switch (commandId) {
    case "link":
      return "Select text before adding a link.";
    case "undo":
      return "There is no document edit to undo.";
    case "redo":
      return "There is no document edit to redo.";
    default:
      return "This formatting command is unavailable for the current selection.";
  }
};
