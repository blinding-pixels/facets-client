import {
  MarkdownParser,
  MarkdownSerializer,
  type MarkdownSerializerState,
  defaultMarkdownParser,
  defaultMarkdownSerializer
} from "prosemirror-markdown";
import type { Node as ProseMirrorNode } from "prosemirror-model";
import { documentSchema } from "./schema";

export const DOCUMENT_MARKDOWN_SUPPORTED_SUBSET = [
  "paragraphs",
  "headings",
  "blockquotes",
  "bullet lists",
  "ordered lists",
  "fenced and indented code blocks",
  "hard breaks",
  "bold",
  "italics",
  "inline code",
  "links"
] as const;

export type DocumentMarkdownParseResult =
  | { status: "parsed"; doc: ProseMirrorNode }
  | { status: "denied"; unavailableReason: string; unsupportedTokens: string[] };

const markdownParser = new MarkdownParser(
  documentSchema,
  defaultMarkdownParser.tokenizer,
  Object.fromEntries(
    Object.entries(defaultMarkdownParser.tokens).filter(([token]) => token !== "hr" && token !== "image")
  )
);

export interface MarkdownFileEmbedLink {
  label: string;
  href: string;
}

declare module "prosemirror-markdown" {
  interface MarkdownSerializerState {
    out: string;
  }
}

const MARKDOWN_WRITTEN_CHUNK_LENGTH = 4096;

const createMarkdownSerializer = (
  fileEmbedLinks: ReadonlyMap<string, MarkdownFileEmbedLink>,
  written: string[]
) => {
  const nodes: MarkdownSerializer["nodes"] = {
    ...defaultMarkdownSerializer.nodes,
    file_embed(state, node) {
      const link = fileEmbedLinks.get(String(node.attrs.fileId));
      const label = String(node.attrs.alt) || link?.label || "Attached file";
      state.write(link ? `[${state.esc(label)}](<${link.href}>)` : state.esc(label));
      state.closeBlock(node);
    }
  };
  return new MarkdownSerializer(
    Object.fromEntries(
      Object.entries(nodes).map(([name, render]) => [
        name,
        (state: MarkdownSerializerState, node: ProseMirrorNode, parent: ProseMirrorNode, index: number) => {
          render(state, node, parent, index);
          if (state.out.length > MARKDOWN_WRITTEN_CHUNK_LENGTH) {
            written.push(state.out.slice(0, -2));
            state.out = state.out.slice(-2);
          }
        }
      ])
    ),
    defaultMarkdownSerializer.marks,
    { strict: true }
  );
};

const supportedMarkdownTokens = new Set([
  "blockquote",
  "bullet_list",
  "code_block",
  "code_inline",
  "em",
  "fence",
  "hardbreak",
  "heading",
  "inline",
  "link",
  "list_item",
  "ordered_list",
  "paragraph",
  "softbreak",
  "strong",
  "text"
]);

const unsupportedTokenLabels: Record<string, string> = {
  html_block: "HTML block",
  html_inline: "inline HTML",
  hr: "horizontal rule",
  image: "image"
};

interface MarkdownToken {
  type: string;
  content?: string;
  children?: MarkdownToken[] | null;
}

export const parseMarkdownDocument = (
  markdown: string
): DocumentMarkdownParseResult => {
  const unsupportedTokens = findUnsupportedMarkdownTokens(markdown);
  if (unsupportedTokens.length > 0) {
    return {
      status: "denied",
      unavailableReason: "This file has formatting Facets can't import. Choose another file.",
      unsupportedTokens
    };
  }

  try {
    const parsed = markdownParser.parse(markdown);
    return { status: "parsed", doc: parsed };
  } catch {
    return {
      status: "denied",
      unavailableReason: "This file couldn't be read as Markdown. Choose another file.",
      unsupportedTokens: ["parse error"]
    };
  }
};

export const serializeMarkdownDocument = (
  doc: ProseMirrorNode,
  fileEmbedLinks: ReadonlyMap<string, MarkdownFileEmbedLink> = new Map()
): string => {
  const written: string[] = [];
  const tail = createMarkdownSerializer(fileEmbedLinks, written).serialize(doc, { tightLists: false });
  const markdown = written.join("") + tail;
  return markdown.endsWith("\n") ? markdown : `${markdown}\n`;
};

const findUnsupportedMarkdownTokens = (markdown: string): string[] => {
  const unsupported = new Set<string>();
  const tokens = defaultMarkdownParser.tokenizer.parse(markdown, {});

  const inspect = (token: MarkdownToken) => {
    const normalized = normalizeTokenType(token.type);
    if (!supportedMarkdownTokens.has(normalized)) {
      unsupported.add(unsupportedTokenLabels[normalized] ?? normalized);
    }
    if (normalized === "text" && containsHtmlTag(token.content ?? "")) {
      unsupported.add((token.content ?? "").trimStart().startsWith("<") ? "HTML block" : "inline HTML");
    }

    token.children?.forEach(inspect);
  };

  tokens.forEach(inspect);
  return [...unsupported].sort((left, right) => left.localeCompare(right));
};

const normalizeTokenType = (type: string): string => type.replace(/_(open|close)$/, "");

const containsHtmlTag = (value: string): boolean => /<\/?[A-Za-z][A-Za-z0-9:-]*(?:\s[^>]*)?>/.test(value);

export const sanitizeMarkdownExportComponent = (value: string): string =>
  [...value]
    .map((character) =>
      character === "/" || character === "\\" || character === ":" || character.charCodeAt(0) < 32 || character.charCodeAt(0) === 127
        ? "-"
        : character
    )
    .join("")
    .trim()
    .replace(/^\.+|\.+$/g, "");

export const markdownSideFileHref = (folder: string, fileName: string): string =>
  `${encodeURIComponent(folder)}/${encodeURIComponent(fileName)}`;

export const fileEmbedIdsInDocument = (doc: ProseMirrorNode): string[] => {
  const fileIds: string[] = [];
  doc.descendants((node) => {
    if (node.type.name === "file_embed") fileIds.push(String(node.attrs.fileId));
  });
  return [...new Set(fileIds)];
};
