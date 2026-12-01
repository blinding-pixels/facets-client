import * as Y from "yjs";
import type { DocumentBlock } from "./types";

export interface DocumentProseMirrorBlockShape {
  attrs: Record<string, number | string>;
  nodeName: "code_block" | "heading" | "paragraph";
}

export const documentBlockProseMirrorShape = (block: DocumentBlock): DocumentProseMirrorBlockShape => {
  const attrs: DocumentProseMirrorBlockShape["attrs"] = {};

  if (block.kind === "heading") {
    return {
      attrs: {
        ...attrs,
        level: block.level ?? 1
      },
      nodeName: "heading"
    };
  }

  if (block.kind === "codeBlock") {
    return {
      attrs: {
        ...attrs,
        params: block.language ?? ""
      },
      nodeName: "code_block"
    };
  }

  return { attrs, nodeName: "paragraph" };
};

export const createDocumentBlockFragmentElement = (block: DocumentBlock): Y.XmlElement => {
  const { attrs, nodeName } = documentBlockProseMirrorShape(block);
  const element = new Y.XmlElement(nodeName);
  for (const [name, value] of Object.entries(attrs)) {
    element.setAttribute(name, String(value));
  }
  const text = new Y.XmlText();
  text.insert(0, block.text);
  element.insert(0, [text]);
  return element;
};

export const documentBlockItemId = (element: Y.XmlElement): string | null => {
  const id = element._item?.id;
  return id ? `${id.client}:${id.clock}` : null;
};
