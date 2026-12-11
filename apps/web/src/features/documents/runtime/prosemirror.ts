import { createFileEmbedPlugin, type DocumentFileEmbedsBinding } from "./fileEmbeds";
import { baseKeymap } from "prosemirror-commands";
import { keymap } from "prosemirror-keymap";
import { type Node as ProseMirrorNode } from "prosemirror-model";
import { EditorState, Plugin, TextSelection, type Transaction } from "prosemirror-state";
import { Decoration, DecorationSet, EditorView } from "prosemirror-view";
import * as Y from "yjs";
import {
  absolutePositionToRelativePosition,
  initProseMirrorDoc,
  relativePositionToAbsolutePosition,
  ySyncPlugin,
  ySyncPluginKey,
  yUndoPlugin
} from "y-prosemirror";
import { DOCUMENT_COLLECTIONS } from "@facets/contracts";
import type {
  DocumentCommentAnchor,
  DocumentCommentRecord,
  DocumentRelativePositionJson
} from "../../../domains/document";
import {
  fileEmbedIdsInDocument,
  parseMarkdownDocument,
  serializeMarkdownDocument,
  type MarkdownFileEmbedLink
} from "./markdown";
import {
  createDocumentCharacterLimitPlugin,
  documentCharacterFill,
  documentGrowsPastCharacterLimit,
  type DocumentCharacterFill
} from "./documentCharacterLimit";
import { createDocumentInputRules } from "./documentInputRules";
import { documentSchema } from "./schema";
import {
  createDocumentFormattingKeymapPlugin,
  DocumentFormattingController,
  type DocumentFormattingCommandId,
  type DocumentFormattingCommandResult,
  type DocumentFormattingState,
  type DocumentLinkApplyResult,
  type DocumentLinkRequest
} from "./formatting";

import { observeDocumentEditor, type DocumentEditorCheckpoint } from "./documentEditorDiagnostics";

type ProsemirrorMapping = Map<Y.AbstractType<unknown>, ProseMirrorNode | ProseMirrorNode[]>;

export interface DocumentCommentAnchorResolution {
  commentId: string;
  status: "resolved" | "unresolved";
}

export interface DocumentEditorRuntimeController {
  checkpoint: (phase: DocumentEditorCheckpoint) => void;
  applyLink: (href: string) => DocumentLinkApplyResult;
  destroy: () => void;
  refreshEditable: () => void;
  exportMarkdown: (fileEmbedLinks?: ReadonlyMap<string, MarkdownFileEmbedLink>) => string | null;
  currentDocument: () => ProseMirrorNode | null;
  fileEmbedIds: () => string[];
  focusAnchor: (comment: DocumentCommentRecord) => "resolved" | "unresolved";
  focusDocumentStart: () => void;
  formattingState: () => DocumentFormattingState;
  selectionAnchor: () => DocumentCommentAnchor | null;
  importMarkdown: (markdown: string) => { status: "applied" | "denied"; unavailableReason: string | null };
  refreshCommentDecorations: () => void;
  restoreFormattingSelection: () => void;
  runFormattingCommand: (commandId: DocumentFormattingCommandId) => DocumentFormattingCommandResult;
}

interface DocumentEditorMountOptions {
  characterLimit: number;
  comments: () => DocumentCommentRecord[];
  editable: () => boolean;
  element: HTMLElement;
  onAnchorResolutionsChange: (resolutions: DocumentCommentAnchorResolution[]) => void;
  onCharacterFillChange: (fill: DocumentCharacterFill) => void;
  onCharacterLimitRefusal: () => void;
  onFormattingStateChange: (state: DocumentFormattingState) => void;
  onLinkRequest: (request: DocumentLinkRequest) => void;
  onSelectionAnchorChange: (anchor: DocumentCommentAnchor | null) => void;
  publishesEveryCommentTargetEdit: () => boolean;
  yDoc: Y.Doc;
  fileEmbeds?: DocumentFileEmbedsBinding | null;
}

export const getDocumentProseMirrorFragment = (doc: Y.Doc): Y.XmlFragment =>
  doc.getXmlFragment(DOCUMENT_COLLECTIONS.prosemirror);

export const mountDocumentEditor = ({
  characterLimit,
  comments,
  editable,
  element,
  fileEmbeds,
  onAnchorResolutionsChange,
  onCharacterFillChange,
  onCharacterLimitRefusal,
  onFormattingStateChange,
  onLinkRequest,
  onSelectionAnchorChange,
  publishesEveryCommentTargetEdit,
  yDoc
}: DocumentEditorMountOptions): DocumentEditorRuntimeController => {
  const fragment = getDocumentProseMirrorFragment(yDoc);
  const { doc: projectedDoc, mapping } = initProseMirrorDoc(
    fragment,
    documentSchema
  );
  const doc =
    fragment.length === 0
      ? documentSchema.topNodeType.createAndFill() ?? projectedDoc
      : projectedDoc;
  let view: EditorView | null = null;
  let diagnostics: ReturnType<typeof observeDocumentEditor> | null = null;
  let selectionStateFrame: number | null = null;
  let selectionStateTask: ReturnType<typeof setTimeout> | null = null;
  let characterFill: DocumentCharacterFill | null = null;
  const reportCharacterFill = (current: ProseMirrorNode) => {
    const next = documentCharacterFill(current.content.size, characterLimit);
    if (next !== characterFill) {
      characterFill = next;
      onCharacterFillChange(next);
    }
  };
  const formattingController = new DocumentFormattingController(() => view, onLinkRequest);
  let publishedCommentTarget: CommentTarget | null | undefined;
  const mapPublishedCommentTarget = (transaction: Transaction) => {
    if (!publishedCommentTarget || !transaction.docChanged) {
      return;
    }
    const from = transaction.mapping.mapResult(publishedCommentTarget.from, 1);
    const to = transaction.mapping.mapResult(publishedCommentTarget.to, -1);
    publishedCommentTarget = from.deleted || to.deleted
      ? undefined
      : { ...publishedCommentTarget, from: from.pos, to: to.pos };
  };
  const publishSelectionState = () => {
    if (!view) {
      return;
    }
    const commentTarget = selectionCommentTarget(view.state);
    if (
      publishedCommentTarget === undefined ||
      publishesEveryCommentTargetEdit() ||
      !commentTargetsEqual(commentTarget, publishedCommentTarget)
    ) {
      publishedCommentTarget = commentTarget;
      onSelectionAnchorChange(selectionAnchorFromState(view.state, fragment, mapping));
    }
    onFormattingStateChange(formattingController.createState());
  };
  const schedulePublishSelectionStateAfterPaint = () => {
    if (selectionStateFrame !== null || selectionStateTask !== null) {
      return;
    }
    selectionStateFrame = requestAnimationFrame(() => {
      selectionStateFrame = null;
      selectionStateTask = setTimeout(() => {
        selectionStateTask = null;
        publishSelectionState();
      }, 0);
    });
  };
  const plugins = [
    ...createProductionEditorPlugins({
      characterLimit, comments, fragment, mapping, onAnchorResolutionsChange, onCharacterLimitRefusal, yDoc,
      formattingController
    }),
    ...(fileEmbeds ? [createFileEmbedPlugin(fileEmbeds)] : [])
  ];

  view = new EditorView(element, {
    state: createInitialEditorState(doc, plugins),
    editable,
    dispatchTransaction(transaction) {
      if (!view) {
        return;
      }

      const sync = transaction.getMeta(ySyncPluginKey);
      const origin = sync?.isUndoRedoOperation ? "history" : sync?.isChangeOrigin ? "binding" : transaction.docChanged ? "local" : "selection";
      diagnostics?.observe(`${origin}-before`);
      const nextState = view.state.apply(transaction);
      mapPublishedCommentTarget(transaction);
      view.updateState(nextState);
      formattingController.captureSelection(nextState);
      schedulePublishSelectionStateAfterPaint();
      reportCharacterFill(nextState.doc);
      diagnostics?.observe(`${origin}-after`);
    }
  });

  view.dom.setAttribute("aria-label", "Document editor body");
  view.dom.setAttribute("aria-multiline", "true");
  view.dom.setAttribute("role", "textbox");
  view.dom.className =
    "ProseMirror min-h-64 whitespace-pre-wrap rounded-control px-md py-md text-body text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

  diagnostics = observeDocumentEditor(view);
  formattingController.captureSelection(view.state);
  publishSelectionState();
  reportCharacterFill(view.state.doc);
  onAnchorResolutionsChange(resolveCommentAnchors(yDoc, fragment, mapping, comments()));

  return {
    checkpoint: (phase) => diagnostics?.observe(phase),
    applyLink: (href) => formattingController.applyLink(href),
    destroy: () => {
      if (selectionStateFrame !== null) cancelAnimationFrame(selectionStateFrame);
      if (selectionStateTask !== null) clearTimeout(selectionStateTask);
      selectionStateFrame = null;
      selectionStateTask = null;
      diagnostics?.destroy();
      view?.destroy();
      view = null;
    },
    refreshEditable: () => view?.setProps({}),
    exportMarkdown: (fileEmbedLinks) =>
      view ? serializeMarkdownDocument(view.state.doc, fileEmbedLinks) : null,
    currentDocument: () => view?.state.doc ?? null,
    fileEmbedIds: () => (view ? fileEmbedIdsInDocument(view.state.doc) : []),
    focusAnchor: (comment) => {
      if (!view) {
        return "unresolved";
      }

      return focusCommentAnchor(view, yDoc, fragment, mapping, comment);
    },
    focusDocumentStart: () => {
      if (!view) {
        return;
      }

      focusDocumentStart(view);
    },
    formattingState: () => formattingController.createState(),
    selectionAnchor: () => (view ? selectionAnchorFromState(view.state, fragment, mapping) : null),
    importMarkdown: (markdown) => {
      const editorView = view;
      if (!editorView) {
        return { status: "denied", unavailableReason: "The document editor is unavailable." };
      }

      const parsed = parseMarkdownDocument(markdown);
      if (parsed.status === "denied") {
        return { status: "denied", unavailableReason: parsed.unavailableReason };
      }
      if (documentGrowsPastCharacterLimit(editorView.state.doc.content.size, parsed.doc.content.size, characterLimit)) {
        return { status: "denied", unavailableReason: documentImportTooLargeMessage };
      }

      const tr = editorView.state.tr.replaceWith(0, editorView.state.doc.content.size, parsed.doc.content);
      tr.setSelection(TextSelection.atStart(tr.doc));
      editorView.dispatch(tr.scrollIntoView());
      return { status: "applied", unavailableReason: null };
    },
    refreshCommentDecorations: () => {
      if (!view) {
        return;
      }

      view.dispatch(view.state.tr.setMeta(commentDecorationRefreshMetaKey, true));
      onAnchorResolutionsChange(resolveCommentAnchors(yDoc, fragment, mapping, comments()));
    },
    restoreFormattingSelection: () => formattingController.restoreCapturedSelection(),
    runFormattingCommand: (commandId) => formattingController.runCommand(commandId)
  };
};

const commentDecorationRefreshMetaKey = "facets-document-comment-decoration-refresh";

export const documentImportTooLargeMessage = "This file is too large to import into this document.";

const createInitialEditorState = (doc: ProseMirrorNode, plugins: Plugin[]): EditorState => {
  const state = EditorState.create({ doc, schema: documentSchema, plugins });
  const selectionPosition = Math.min(1, state.doc.content.size);
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, selectionPosition)));
};

export const createProductionEditorPlugins = ({
  characterLimit, fragment, mapping, comments, onAnchorResolutionsChange, onCharacterLimitRefusal, yDoc,
  formattingController
}: Pick<DocumentEditorMountOptions,
  "characterLimit" | "comments" | "onAnchorResolutionsChange" | "onCharacterLimitRefusal" | "yDoc"
> & {
  fragment: Y.XmlFragment;
  mapping: ProsemirrorMapping;
  formattingController: DocumentFormattingController;
}): Plugin[] => [
  createDocumentCharacterLimitPlugin(characterLimit, onCharacterLimitRefusal),
  ySyncPlugin(fragment, { mapping }),
  yUndoPlugin(),
  createCommentDecorationsPlugin({
    comments, fragment, getMapping: () => mapping, onAnchorResolutionsChange, yDoc
  }),
  createDocumentInputRules(),
  createDocumentFormattingKeymapPlugin(formattingController),
  keymap(baseKeymap)
];

const createCommentDecorationsPlugin = ({
  comments,
  fragment,
  getMapping,
  onAnchorResolutionsChange,
  yDoc
}: {
  comments: () => DocumentCommentRecord[];
  fragment: Y.XmlFragment;
  getMapping: () => ProsemirrorMapping;
  onAnchorResolutionsChange: (resolutions: DocumentCommentAnchorResolution[]) => void;
  yDoc: Y.Doc;
}): Plugin<DecorationSet> =>
  new Plugin<DecorationSet>({
    state: {
      init: (_, state) => buildCommentDecorations(state.doc, yDoc, fragment, getMapping(), comments(), onAnchorResolutionsChange),
      apply: (transaction, previous, _, state) => {
        if (!transaction.docChanged && !transaction.getMeta(commentDecorationRefreshMetaKey)) {
          return previous.map(transaction.mapping, transaction.doc);
        }

        return buildCommentDecorations(state.doc, yDoc, fragment, getMapping(), comments(), onAnchorResolutionsChange);
      }
    },
    props: {
      decorations(state) {
        return this.getState(state);
      }
    }
  });

const buildCommentDecorations = (
  doc: EditorState["doc"],
  yDoc: Y.Doc,
  fragment: Y.XmlFragment,
  mapping: ProsemirrorMapping,
  comments: DocumentCommentRecord[],
  onAnchorResolutionsChange: (resolutions: DocumentCommentAnchorResolution[]) => void
): DecorationSet => {
  const decorations: Decoration[] = [];
  const resolutions: DocumentCommentAnchorResolution[] = [];

  for (const comment of comments) {
    const range = resolveCommentRange(yDoc, fragment, mapping, comment);
    if (!range || comment.status !== "open") {
      resolutions.push({ commentId: comment.id, status: range ? "resolved" : "unresolved" });
      continue;
    }

    decorations.push(
      Decoration.inline(range.from, range.to, {
        class: "bg-accent/10 outline outline-1 outline-accent",
        "data-document-comment-id": comment.id
      })
    );
    resolutions.push({ commentId: comment.id, status: "resolved" });
  }

  onAnchorResolutionsChange(resolutions);
  return DecorationSet.create(doc, decorations);
};

const selectionAnchorFromState = (
  state: EditorState,
  fragment: Y.XmlFragment,
  mapping: ProsemirrorMapping
): DocumentCommentAnchor | null => {
  const range = selectionCommentRange(state);
  if (!range) {
    return null;
  }

  const start = absolutePositionToRelativePosition(range.from, fragment, mapping);
  const end = absolutePositionToRelativePosition(range.to, fragment, mapping);
  const selectedText = state.doc.textBetween(range.from, range.to, " ").trim();

  return {
    start: serializeRelativePosition(start),
    end: serializeRelativePosition(end),
    preview: range.preview,
    selectedText: selectedText.length > 0 ? selectedText : null
  };
};

interface CommentTarget {
  kind: "range" | "textblock";
  from: number;
  to: number;
}

const selectionCommentTarget = (state: EditorState): CommentTarget | null => {
  if (!state.selection.empty) {
    return { kind: "range", from: state.selection.from, to: state.selection.to };
  }
  const paragraph = findParagraphSelection(state);
  return paragraph
    ? { kind: "textblock", from: paragraph.position, to: paragraph.position + paragraph.node.nodeSize }
    : null;
};

const commentTargetsEqual = (left: CommentTarget | null, right: CommentTarget | null): boolean =>
  left === right || (left !== null && right !== null && left.kind === right.kind && left.from === right.from && left.to === right.to);

const selectionCommentRange = (
  state: EditorState
): { from: number; to: number; preview: string } | null => {
  if (!state.selection.empty) {
    return {
      from: state.selection.from,
      to: state.selection.to,
      preview: state.doc.textBetween(state.selection.from, state.selection.to, " ").trim() || "Selected text"
    };
  }

  const paragraph = findParagraphSelection(state);
  if (!paragraph) {
    return null;
  }

  return {
    from: paragraph.position + 1,
    to: Math.max(paragraph.position + 1, paragraph.position + paragraph.node.nodeSize - 1),
    preview: paragraph.node.textContent.trim() || "Empty paragraph"
  };
};

const findParagraphSelection = (
  state: EditorState
): { node: EditorState["doc"]; position: number } | null => {
  const resolved = state.selection.$from;

  for (let depth = resolved.depth; depth >= 0; depth -= 1) {
    const node = resolved.node(depth);
    if (!node.isTextblock || !isAnchorTextblock(node)) {
      continue;
    }

    if (depth === 0) {
      return null;
    }

    return {
      node,
      position: resolved.before(depth)
    };
  }

  return null;
};

const focusCommentAnchor = (
  view: EditorView,
  yDoc: Y.Doc,
  fragment: Y.XmlFragment,
  mapping: ProsemirrorMapping,
  comment: DocumentCommentRecord
): "resolved" | "unresolved" => {
  const range = resolveCommentRange(yDoc, fragment, mapping, comment);
  if (!range) {
    focusDocumentStart(view);
    return "unresolved";
  }

  const selection = TextSelection.create(view.state.doc, range.from, range.to);
  view.dispatch(view.state.tr.setSelection(selection).scrollIntoView());
  view.focus();
  return "resolved";
};

const focusDocumentStart = (view: EditorView): void => {
  const selection = TextSelection.create(view.state.doc, Math.min(1, view.state.doc.content.size));
  view.dispatch(view.state.tr.setSelection(selection).scrollIntoView());
  view.focus();
};

const resolveCommentAnchors = (
  yDoc: Y.Doc,
  fragment: Y.XmlFragment,
  mapping: ProsemirrorMapping,
  comments: DocumentCommentRecord[]
): DocumentCommentAnchorResolution[] =>
  comments.map((comment) => ({
    commentId: comment.id,
    status: resolveCommentRange(yDoc, fragment, mapping, comment) ? "resolved" : "unresolved"
  }));

const resolveCommentRange = (
  yDoc: Y.Doc,
  fragment: Y.XmlFragment,
  mapping: ProsemirrorMapping,
  comment: DocumentCommentRecord
): { from: number; to: number } | null => {
  const start = toYRelativePosition(comment.anchor.start);
  const end = toYRelativePosition(comment.anchor.end);
  if (!start || !end) {
    return null;
  }

  const from = relativePositionToAbsolutePosition(yDoc, fragment, start, mapping);
  const to = relativePositionToAbsolutePosition(yDoc, fragment, end, mapping);
  if (from === null || to === null || to <= from) {
    return null;
  }

  return { from, to };
};

const isAnchorTextblock = (node: ProseMirrorNode): boolean =>
  node.type.name === "paragraph" || node.type.name === "heading" || node.type.name === "code_block";

const serializeRelativePosition = (position: unknown): DocumentRelativePositionJson => {
  const value = structuredClone(position) as DocumentRelativePositionJson;
  return {
    type: value.type ? { ...value.type } : null,
    tname: value.tname,
    item: value.item ? { ...value.item } : null,
    assoc: value.assoc
  };
};

const toYRelativePosition = (position: DocumentRelativePositionJson): Y.RelativePosition | null => {
  try {
    return Y.createRelativePositionFromJSON(position);
  } catch {
    return null;
  }
};
