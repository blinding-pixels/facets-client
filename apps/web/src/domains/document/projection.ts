import * as Y from "yjs";
import {
  DOCUMENT_COLLECTIONS,
  DOCUMENT_COMMENT_FIELDS,
  DOCUMENT_META_FIELDS
} from "@facets/contracts";
import type {
  DocumentBlock,
  DocumentCommentRecord,
  DocumentCommentStatus,
  DocumentProjection,
  DocumentRecord,
  DocumentRelativePositionJson
} from "./types";

import { documentBlockItemId } from "./prosemirrorBlocks";

type DocumentCommentShape = Record<string, unknown>;

export const projectDocument = (record: DocumentRecord): DocumentProjection => {
  const comments = [...record.comments].sort((left, right) =>
    left.createdAt.localeCompare(right.createdAt) || left.id.localeCompare(right.id)
  );
  const plainText = record.blocks
    .map((block) => block.text.trim())
    .filter((block) => block.length > 0)
    .join("\n\n");

  return {
    title: record.title,
    updatedAt: record.updatedAt,
    blocks: record.blocks,
    plainText,
    comments,
    totalComments: comments.length,
    openComments: comments.filter((comment) => comment.status === "open").length,
    resolvedComments: comments.filter((comment) => comment.status === "resolved").length
  };
};

export const readDocument = (doc: Y.Doc): DocumentRecord => {
  const meta = doc.getMap<unknown>(DOCUMENT_COLLECTIONS.meta);
  const prosemirror = doc.getXmlFragment(DOCUMENT_COLLECTIONS.prosemirror);
  const commentMap = doc.getMap<DocumentCommentShape>(DOCUMENT_COLLECTIONS.comments);
  const prosemirrorBlocks = readProseMirrorBlocks(prosemirror);

  return {
    title: requiredString(meta.get(DOCUMENT_META_FIELDS.title)),
    updatedAt: nullableString(meta.get(DOCUMENT_META_FIELDS.updatedAt)),
    blocks: prosemirrorBlocks,
    comments: Array.from(commentMap.values()).flatMap(readComment)
  };
};

const readComment = (value: DocumentCommentShape): DocumentCommentRecord[] => {
  const id = requiredString(value[DOCUMENT_COMMENT_FIELDS.id]);
  const body = requiredString(value[DOCUMENT_COMMENT_FIELDS.body]);
  const status = parseCommentStatus(value[DOCUMENT_COMMENT_FIELDS.status]);
  const anchorStart = parseRelativePosition(value[DOCUMENT_COMMENT_FIELDS.anchorStart]);
  const anchorEnd = parseRelativePosition(value[DOCUMENT_COMMENT_FIELDS.anchorEnd]);
  const anchorPreview = requiredString(value[DOCUMENT_COMMENT_FIELDS.anchorBlockPreview]);
  const authorName = requiredString(value[DOCUMENT_COMMENT_FIELDS.authorName]);
  const createdAt = requiredString(value[DOCUMENT_COMMENT_FIELDS.createdAt]);
  const updatedAt = requiredString(value[DOCUMENT_COMMENT_FIELDS.updatedAt]);

  if (!id || !body || !status || !anchorStart || !anchorEnd || !anchorPreview || !authorName || !createdAt || !updatedAt) {
    return [];
  }

  return [
    {
      id,
      body,
      status,
      anchor: {
        start: anchorStart,
        end: anchorEnd,
        preview: anchorPreview,
        selectedText: nullableString(value[DOCUMENT_COMMENT_FIELDS.anchorSelectedText])
      },
      authorName,
      createdAt,
      updatedAt
    }
  ];
};

const readProseMirrorBlocks = (fragment: Y.XmlFragment): DocumentBlock[] => {
  const blocks: DocumentBlock[] = [];
  fragment.toArray().forEach((value) => {
    readProseMirrorBlock(value, blocks);
  });
  return blocks;
};

type DocumentXmlNode = Y.XmlElement | Y.XmlText | Y.XmlHook;

const readProseMirrorBlock = (value: DocumentXmlNode, blocks: DocumentBlock[]): void => {
  if (!(value instanceof Y.XmlElement)) {
    return;
  }

  const id = documentBlockItemId(value);
  if (!id) return;

  if (value.nodeName === "paragraph") {
    blocks.push({
      id,
      kind: "paragraph",
      text: value.toArray().map(readXmlText).join("")
    });
    return;
  }

  if (value.nodeName === "heading") {
    blocks.push({
      id,
      kind: "heading",
      level: parseHeadingLevel(value.getAttribute("level")),
      text: value.toArray().map(readXmlText).join("")
    });
    return;
  }

  if (value.nodeName === "code_block") {
    blocks.push({
      id,
      kind: "codeBlock",
      language: nullableString(value.getAttribute("params")),
      text: value.toArray().map(readXmlText).join("")
    });
    return;
  }

  value.toArray().forEach((child) => {
    readProseMirrorBlock(child, blocks);
  });
};

const readXmlText = (value: DocumentXmlNode): string => {
  if (value instanceof Y.XmlText) {
    return value.toString();
  }

  if (value instanceof Y.XmlElement) {
    if (value.nodeName === "hard_break") {
      return "\n";
    }

    return value.toArray().map(readXmlText).join("");
  }

  return "";
};

const requiredString = (value: unknown): string => (typeof value === "string" ? value.trim() : "");

const nullableString = (value: unknown): string | null => {
  if (typeof value !== "string") {
    return null;
  }

  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
};

const parseRelativePosition = (value: unknown): DocumentRelativePositionJson | null => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }

  const candidate = value as Partial<DocumentRelativePositionJson>;
  const type = parseRelativePositionId(candidate.type);
  const item = parseRelativePositionId(candidate.item);
  const tname = candidate.tname === null || typeof candidate.tname === "string" ? candidate.tname : null;
  const assoc = typeof candidate.assoc === "number" ? candidate.assoc : undefined;

  if (type === undefined || item === undefined) {
    return null;
  }

  return {
    type,
    tname,
    item,
    assoc
  };
};

const parseRelativePositionId = (value: unknown): DocumentRelativePositionJson["type"] | undefined => {
  if (value === null || value === undefined) {
    return null;
  }

  if (typeof value !== "object" || Array.isArray(value)) {
    return undefined;
  }

  const candidate = value as { client?: unknown; clock?: unknown };
  return typeof candidate.client === "number" && typeof candidate.clock === "number"
    ? {
        client: candidate.client,
        clock: candidate.clock
      }
    : undefined;
};

const parseHeadingLevel = (value: unknown): number => {
  const numeric = typeof value === "number" ? value : Number(value);
  return Number.isInteger(numeric) && numeric >= 1 && numeric <= 6 ? numeric : 1;
};

const parseCommentStatus = (value: unknown): DocumentCommentStatus | null =>
  value === "open" || value === "resolved" ? value : null;

