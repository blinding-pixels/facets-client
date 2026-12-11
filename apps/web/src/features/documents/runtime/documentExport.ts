import type { ExportDocumentBlockDto, ExportDocumentRunDto } from "@facets/contracts";
import { DOMSerializer, type Node as ProseMirrorNode } from "prosemirror-model";
import { documentSchema } from "./schema";

interface ListPlace {
  list: number;
  level: number;
  ordered: boolean;
  start: number;
}

export interface PrintedFileEmbed {
  label: string;
  src: string | null;
}

const inlineRuns = (node: ProseMirrorNode): ExportDocumentRunDto[] => {
  const runs: ExportDocumentRunDto[] = [];
  node.forEach((child) => {
    if (child.type.name === "hard_break") {
      const last = runs.at(-1);
      if (last) last.text += "\n";
      else runs.push({ text: "\n", bold: false, italic: false, code: false, link: null });
      return;
    }
    if (!child.isText) return;
    const link = child.marks.find((mark) => mark.type.name === "link");
    runs.push({
      text: child.text ?? "",
      bold: child.marks.some((mark) => mark.type.name === "strong"),
      italic: child.marks.some((mark) => mark.type.name === "em"),
      code: child.marks.some((mark) => mark.type.name === "code"),
      link: link ? String(link.attrs.href) : null
    });
  });
  return runs;
};

export const documentExportBlocks = (
  doc: ProseMirrorNode,
  embedLabel: (fileId: string, alt: string) => { label: string; image: boolean }
): ExportDocumentBlockDto[] => {
  const blocks: ExportDocumentBlockDto[] = [];
  let nextList = 0;
  const visit = (parent: ProseMirrorNode, quoteDepth: number, place: ListPlace | null, marker: { first: boolean }) => {
    parent.forEach((node) => {
      const name = node.type.name;
      if (name === "blockquote") {
        visit(node, Math.min(quoteDepth + 1, 255), place, marker);
        return;
      }
      if (name === "bullet_list" || name === "ordered_list") {
        const list: ListPlace = {
          list: nextList,
          level: place ? Math.min(place.level + 1, 8) : 0,
          ordered: name === "ordered_list",
          start: name === "ordered_list" ? Math.max(1, Number(node.attrs.order) || 1) : 1
        };
        nextList += 1;
        node.forEach((item) => visit(item, quoteDepth, list, { first: true }));
        return;
      }
      const kind: ExportDocumentBlockDto["kind"] =
        name === "heading"
          ? { kind: "heading", level: Number(node.attrs.level) || 1 }
          : name === "code_block"
            ? { kind: "code" }
            : name === "file_embed"
              ? { kind: "file", fileId: String(node.attrs.fileId), ...embedLabel(String(node.attrs.fileId), String(node.attrs.alt)) }
              : { kind: "paragraph" };
      blocks.push({
        kind,
        quoteDepth,
        list: place ? { ...place, marker: marker.first } : null,
        runs:
          name === "code_block"
            ? [{ text: node.textContent, bold: false, italic: false, code: true, link: null }]
            : name === "file_embed"
              ? []
              : inlineRuns(node)
      });
      marker.first = false;
    });
  };
  visit(doc, 0, null, { first: false });
  return blocks;
};

export const DOCUMENT_PRINT_ROOT_ID = "facets-document-print";


export const mountDocumentPrint = (
  doc: ProseMirrorNode,
  embeds: ReadonlyMap<string, PrintedFileEmbed>
): { ready: Promise<void>; remove: () => void } => {
  document.getElementById(DOCUMENT_PRINT_ROOT_ID)?.remove();
  const root = document.createElement("article");
  root.id = DOCUMENT_PRINT_ROOT_ID;
  root.setAttribute("aria-hidden", "true");
  root.lang = document.documentElement.lang || "en";
  root.append(DOMSerializer.fromSchema(documentSchema).serializeFragment(doc.content));
  const loading: Promise<unknown>[] = [];
  root.querySelectorAll<HTMLElement>("[data-file-embed]").forEach((placeholder) => {
    const embed = embeds.get(placeholder.dataset.fileEmbed ?? "");
    const label = placeholder.dataset.alt || embed?.label || "Attached file";
    if (embed?.src) {
      const image = document.createElement("img");
      image.alt = label;
      image.src = embed.src;
      placeholder.replaceChildren(image);
      loading.push(image.decode().catch(() => placeholder.replaceChildren(missingImage(label))));
    } else {
      placeholder.replaceChildren(embed ? missingImage(label) : fileName(label));
    }
  });
  document.body.append(root);
  return { ready: Promise.all(loading).then(() => undefined), remove: () => root.remove() };
};

const missingImage = (label: string): HTMLElement => {
  const box = document.createElement("p");
  box.className = "facets-print-missing";
  box.textContent = label;
  return box;
};

const fileName = (label: string): HTMLElement => {
  const name = document.createElement("p");
  name.className = "facets-print-file";
  name.textContent = label;
  return name;
};
