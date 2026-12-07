import { QueryObserver, type QueryClient } from "@tanstack/react-query";
import type {
  EmbedNativeFilesResponseDto,
  FileEmbedDto,
  FilesUnavailableReasonDto,
  ProjectDocumentScopeDto
} from "@facets/contracts";
import { Plugin, PluginKey } from "prosemirror-state";
import { ySyncPluginKey } from "y-prosemirror";
import type { Node as ProseMirrorNode } from "prosemirror-model";
import { Decoration, DecorationSet, type EditorView, type NodeView } from "prosemirror-view";
import type { EmbedPastedFilesRequest, FacetsDocumentsAdapter } from "../../../platform/documents/adapter";
import { formatBytes } from "../../files";
import { fileEmbedIdsInDocument } from "./markdown";
import { documentsQueryKeys } from "./queryKeys";
import { documentSchema } from "./schema";

export interface DocumentFileEmbedsBinding {
  scope: ProjectDocumentScopeDto;
  queryClient: QueryClient;
  adapter: Pick<FacetsDocumentsAdapter, "queryFileEmbeds" | "embedNativeFiles" | "embedPastedFiles" | "subscribeFilesDropped">;
  documentTitle: () => string;
  openEmbed: (embed: FileEmbedDto) => void;
  onEmbedRemoved: (fileId: string) => void;
  onEmbedNotAdded: (unavailableReason: FilesUnavailableReasonDto | null) => void;
}

export type FileEmbedRendition = "preview" | "original";

export const fileEmbedUrl = (spaceId: string, fileId: string, rendition: FileEmbedRendition): string => {
  const path = `${encodeURIComponent(spaceId)}/${encodeURIComponent(fileId)}/${rendition}`;
  return navigator.userAgent.includes("Windows") || navigator.userAgent.includes("Android")
    ? `http://facets-file.localhost/${path}`
    : `facets-file://${path}`;
};

const attachmentIcon = (extensionHint: string | null): string => {
  switch ((extensionHint ?? "").toLowerCase()) {
    case "pdf":
      return "📄";
    case "zip":
    case "gz":
    case "tar":
      return "🗜";
    case "mp3":
    case "wav":
    case "m4a":
      return "🎵";
    case "mp4":
    case "mov":
    case "webm":
      return "🎬";
    default:
      return "📎";
  }
};

const createEmbedBatcher = (binding: DocumentFileEmbedsBinding) => {
  let pending = new Map<string, Array<(embed: FileEmbedDto | null) => void>>();
  let scheduled = false;
  const flush = async () => {
    const batch = pending;
    pending = new Map();
    scheduled = false;
    const response = await binding.adapter
      .queryFileEmbeds({ spaceId: binding.scope.spaceId, fileIds: [...batch.keys()] })
      .catch(() => null);
    const byId = new Map((response?.embeds ?? []).map((embed) => [embed.fileId, embed]));
    batch.forEach((resolvers, fileId) => {
      const embed = byId.get(fileId) ?? null;
      resolvers.forEach((resolve) => resolve(embed));
    });
  };
  return (fileId: string): Promise<FileEmbedDto | null> =>
    new Promise((resolve) => {
      pending.set(fileId, [...(pending.get(fileId) ?? []), resolve]);
      if (!scheduled) {
        scheduled = true;
        queueMicrotask(() => void flush());
      }
    });
};

const element = <K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string
): HTMLElementTagNameMap[K] => {
  const created = document.createElement(tag);
  created.className = className;
  if (text !== undefined) created.textContent = text;
  return created;
};

interface LocalCopy {
  url: string;
  name: string;
}

const localCopyImage = ({ url, name }: LocalCopy): HTMLImageElement => {
  const img = element("img", "block max-w-full h-auto rounded-sm");
  img.alt = name;
  img.src = url;
  return img;
};

class FileEmbedNodeView implements NodeView {
  dom: HTMLElement;
  private node: ProseMirrorNode;
  private readonly binding: DocumentFileEmbedsBinding;
  private readonly unsubscribe: () => void;
  private readonly localCopy: string | undefined;
  private showingImage = false;

  constructor(
    node: ProseMirrorNode,
    binding: DocumentFileEmbedsBinding,
    load: (fileId: string) => Promise<FileEmbedDto | null>,
    localCopies: Map<string, string>
  ) {
    this.node = node;
    this.binding = binding;
    this.localCopy = localCopies.get(String(node.attrs.fileId));
    localCopies.delete(String(node.attrs.fileId));
    this.dom = element("div", "my-xs");
    this.dom.contentEditable = "false";
    this.dom.dataset.fileEmbed = String(node.attrs.fileId);
    const observer = new QueryObserver<FileEmbedDto | null>(binding.queryClient, {
      queryKey: documentsQueryKeys.fileEmbed(binding.scope.spaceId, String(node.attrs.fileId)),
      queryFn: () => load(String(node.attrs.fileId)),
      staleTime: 0
    });
    this.unsubscribe = observer.subscribe((result) => this.render(result.data ?? null));
    this.render(observer.getCurrentResult().data ?? null);
  }

  private render(embed: FileEmbedDto | null): void {
    if (!embed) {
      this.dom.replaceChildren(...(this.localCopy ? [localCopyImage({ url: this.localCopy, name: String(this.node.attrs.alt) })] : []));
      return;
    }
    const name = embed.displayName || "File";
    if (embed.availability !== "live") {
      this.showingImage = false;
      this.dom.replaceChildren(
        element(
          "p",
          "text-body-sm text-text-secondary",
          embed.availability === "beingAdded"
            ? "Adding a file…"
            : embed.displayName ? `${name} was deleted` : "This file was deleted"
        )
      );
      return;
    }
    const display = embed.display;
    switch (display.kind) {
      case "image": {
        if (this.showingImage) return;
        const img = element("img", "block max-w-full h-auto rounded-sm");
        img.alt = String(this.node.attrs.alt) || name;
        img.width = display.pixelWidth;
        img.height = display.pixelHeight;
        img.style.aspectRatio = `${display.pixelWidth} / ${display.pixelHeight}`;
        img.decoding = "async";
        img.src = this.localCopy ?? fileEmbedUrl(embed.spaceId, embed.fileId, "preview");
        const button = element("button", "block p-0 border-0 bg-transparent cursor-zoom-in");
        button.type = "button";
        button.setAttribute("aria-label", `Open ${img.alt}`);
        button.append(img);
        button.addEventListener("click", () => this.binding.openEmbed(embed));
        this.dom.replaceChildren(button);
        this.showingImage = true;
        return;
      }
      case "pdf": {
        this.showingImage = false;
        const card = this.card(embed, name);
        if (display.preview) {
          const img = element("img", "block max-w-48 h-auto rounded-sm");
          img.alt = "";
          img.width = display.preview.pixelWidth;
          img.height = display.preview.pixelHeight;
          img.src = fileEmbedUrl(embed.spaceId, embed.fileId, "preview");
          card.prepend(img);
        } else {
          card.prepend(element("span", "text-heading-3", "📄"));
        }
        if (display.pageCount !== null) {
          card.append(element("span", "text-body-sm text-text-secondary", `${display.pageCount} pages`));
        }
        this.dom.replaceChildren(card);
        return;
      }
      case "attachment": {
        this.showingImage = false;
        const card = this.card(embed, name);
        card.prepend(element("span", "text-heading-3", attachmentIcon(embed.extensionHint)));
        this.dom.replaceChildren(card);
        return;
      }
      default: {
        const unreachable: never = display;
        return unreachable;
      }
    }
  }

  private card(embed: FileEmbedDto, name: string): HTMLButtonElement {
    const card = element("button", "flex items-center gap-sm rounded-md border border-border-muted px-sm py-xs text-left");
    card.type = "button";
    card.append(element("span", "text-body-sm text-text", name));
    card.append(element("span", "text-body-sm text-text-secondary", formatBytes(embed.sizeBytes)));
    const action =
      embed.openAction.kind === "saveCopyOnly"
        ? `Save a copy of ${name}`
        : embed.openAction.kind === "unavailable"
          ? `${name}: ${embed.openAction.reason === "original-uploading" ? "the original is still uploading" : "not available right now"}`
          : `Open ${name}`;
    card.setAttribute("aria-label", action);
    card.addEventListener("click", () => this.binding.openEmbed(embed));
    return card;
  }

  update(node: ProseMirrorNode): boolean {
    if (node.type !== this.node.type || node.attrs.fileId !== this.node.attrs.fileId) return false;
    this.node = node;
    return true;
  }

  ignoreMutation(): boolean {
    return true;
  }

  destroy(): void {
    this.unsubscribe();
    if (this.localCopy) URL.revokeObjectURL(this.localCopy);
  }
}

interface PendingFileEmbedRange {
  from: number;
  to: number;
  copies: readonly (LocalCopy | null)[];
}

interface PendingFileEmbedChange {
  add?: { id: string } & PendingFileEmbedRange;
  remove?: string;
}

const pendingFileEmbedsKey = new PluginKey<ReadonlyMap<string, PendingFileEmbedRange>>("pendingFileEmbeds");
const embedsInFlight = new Map<Promise<void>, string>();

export const fileEmbedsSettled = (documentId: string): Promise<unknown> =>
  Promise.allSettled([...embedsInFlight].filter(([, embeddingDocumentId]) => embeddingDocumentId === documentId).map(([embedding]) => embedding));

const insertEmbeds = async (
  view: EditorView,
  binding: DocumentFileEmbedsBinding,
  droppedAt: number | null,
  send: (request: EmbedPastedFilesRequest) => Promise<EmbedNativeFilesResponseDto>,
  files: readonly File[] = [],
  localCopies = new Map<string, string>()
): Promise<void> => {
  const dropped = droppedAt === null ? null : Math.min(droppedAt, view.state.doc.content.size);
  const { from, to } = dropped === null ? view.state.selection : { from: dropped, to: dropped };
  const id = crypto.randomUUID();
  const copies = files.map((file) => (file.type.startsWith("image/") ? { url: URL.createObjectURL(file), name: file.name } : null));
  view.dispatch(view.state.tr.setMeta(pendingFileEmbedsKey, { add: { id, from, to, copies: [...copies] } } satisfies PendingFileEmbedChange));
  try {
    const { results } = await send({
      scope: binding.scope,
      clientMutationId: crypto.randomUUID(),
      documentTitle: binding.documentTitle()
    });
    for (const [index, response] of results.entries()) {
      if (!response.embed) {
        binding.onEmbedNotAdded(response.unavailableReason);
        continue;
      }
      const range = view.isDestroyed ? undefined : pendingFileEmbedsKey.getState(view.state)?.get(id);
      if (range === undefined) return;
      const copy = results.length === copies.length ? copies[index] : null;
      if (copy) {
        localCopies.set(response.embed.fileId, copy.url);
        copies[index] = null;
      }
      const transaction = view.state.tr.replaceWith(range.from, range.to, documentSchema.nodes.file_embed.create({ fileId: response.embed.fileId }));
      const after = transaction.mapping.map(range.to);
      view.dispatch(transaction.setMeta(pendingFileEmbedsKey, { add: { id, from: after, to: after, copies: copies.slice(index + 1) } } satisfies PendingFileEmbedChange));
    }
  } catch {
    binding.onEmbedNotAdded(null);
  } finally {
    copies.forEach((copy) => copy && URL.revokeObjectURL(copy.url));
    if (!view.isDestroyed) {
      view.dispatch(view.state.tr.setMeta(pendingFileEmbedsKey, { remove: id } satisfies PendingFileEmbedChange));
    }
  }
};

const embedFiles = (...args: Parameters<typeof insertEmbeds>): void => {
  const embedding = insertEmbeds(...args);
  embedsInFlight.set(embedding, args[1].scope.documentId);
  void embedding.finally(() => embedsInFlight.delete(embedding));
};

const embedFilesDroppedOnView = (view: EditorView, binding: DocumentFileEmbedsBinding) => {
  let unsubscribe: (() => void) | null = null;
  let destroyed = false;
  void binding.adapter
    .subscribeFilesDropped(({ dropId, x, y }) => {
      const target = document.elementFromPoint(x, y);
      const dropped = view.editable && target && view.dom.contains(target) ? view.posAtCoords({ left: x, top: y }) : null;
      if (!dropped) return;
      const $dropped = view.state.doc.resolve(dropped.pos);
      const position = $dropped.parent.isTextblock && $dropped.parentOffset === 0 ? $dropped.before() : dropped.pos;
      embedFiles(view, binding, position, (request) => binding.adapter.embedNativeFiles({ ...request, source: { kind: "drop", dropId } }));
    })
    .then((stop) => {
      if (destroyed) stop();
      else unsubscribe = stop;
    });
  return {
    destroy: () => {
      destroyed = true;
      unsubscribe?.();
    }
  };
};

export const createFileEmbedPlugin = (binding: DocumentFileEmbedsBinding): Plugin => {
  const load = createEmbedBatcher(binding);
  const localCopies = new Map<string, string>();
  return new Plugin({
    key: pendingFileEmbedsKey,
    view: (view) => embedFilesDroppedOnView(view, binding),
    state: {
      init: () => new Map<string, PendingFileEmbedRange>(),
      apply(transaction, pending) {
        const change = transaction.getMeta(pendingFileEmbedsKey) as PendingFileEmbedChange | undefined;
        if (!change && (pending.size === 0 || !transaction.docChanged)) return pending;
        const next = new Map([...pending].map(([id, range]) => {
          const from = transaction.mapping.map(range.from);
          return [id, { ...range, from, to: Math.max(from, transaction.mapping.map(range.to)) }];
        }));
        if (change?.add) {
          const { id, ...range } = change.add;
          next.set(id, range);
        }
        if (change?.remove) next.delete(change.remove);
        return next;
      }
    },
    appendTransaction(transactions, oldState, newState) {
      if (
        !transactions.some((transaction) => transaction.docChanged) ||
        transactions.some((transaction) => transaction.getMeta(ySyncPluginKey)?.isChangeOrigin)
      ) {
        return null;
      }
      const remaining = new Set(fileEmbedIdsInDocument(newState.doc));
      const removed = fileEmbedIdsInDocument(oldState.doc).filter((fileId) => !remaining.has(fileId));
      if (removed.length > 0) queueMicrotask(() => removed.forEach((fileId) => binding.onEmbedRemoved(fileId)));
      return null;
    },
    props: {
      decorations: (state) =>
        DecorationSet.create(
          state.doc,
          [...(pendingFileEmbedsKey.getState(state)?.values() ?? [])].flatMap((range) =>
            range.copies.flatMap((copy) => (copy ? [Decoration.widget(range.from, () => localCopyImage(copy), { key: copy.url })] : []))
          )
        ),
      nodeViews: {
        file_embed: (node) => new FileEmbedNodeView(node, binding, load, localCopies)
      },
      handlePaste(view, event) {
        const files = [...(event.clipboardData?.files ?? [])];
        if (files.length === 0) return false;
        embedFiles(view, binding, null, (request) => binding.adapter.embedPastedFiles(request, files), files, localCopies);
        return true;
      }
    }
  });
};
