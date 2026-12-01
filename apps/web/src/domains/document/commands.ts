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
  DocumentRecord,
  DocumentRelativePositionJson
} from "./types";
import { createDocumentBlockFragmentElement } from "./prosemirrorBlocks";

type DocumentCommentShape = Record<string, unknown>;

export const replaceDocument = (doc: Y.Doc, record: DocumentRecord): void => {
  const meta = doc.getMap<string | null>(DOCUMENT_COLLECTIONS.meta);
  const prosemirror = doc.getXmlFragment(DOCUMENT_COLLECTIONS.prosemirror);
  const comments = doc.getMap<DocumentCommentShape>(DOCUMENT_COLLECTIONS.comments);

  doc.transact(() => {
    meta.set(DOCUMENT_META_FIELDS.title, record.title);
    meta.set(DOCUMENT_META_FIELDS.updatedAt, record.updatedAt ?? null);

    replaceProseMirrorBody(prosemirror, record.blocks);

    for (const key of Array.from(comments.keys())) {
      comments.delete(key);
    }

    for (const comment of record.comments) {
      comments.set(comment.id, createCommentShape(comment));
    }
  });
};

export const addDocumentComment = (doc: Y.Doc, comment: DocumentCommentRecord): void => {
  const comments = doc.getMap<DocumentCommentShape>(DOCUMENT_COLLECTIONS.comments);
  const meta = doc.getMap<string | null>(DOCUMENT_COLLECTIONS.meta);

  doc.transact(() => {
    comments.set(comment.id, createCommentShape(comment));
    meta.set(DOCUMENT_META_FIELDS.updatedAt, comment.updatedAt);
  });
};

export const setDocumentCommentStatus = (
  doc: Y.Doc,
  commentId: string,
  status: DocumentCommentStatus,
  updatedAt: string
): void => {
  const comments = doc.getMap<DocumentCommentShape>(DOCUMENT_COLLECTIONS.comments);
  const comment = comments.get(commentId);
  const meta = doc.getMap<string | null>(DOCUMENT_COLLECTIONS.meta);

  if (!comment) {
    return;
  }

  comments.set(commentId, {
    ...comment,
    [DOCUMENT_COMMENT_FIELDS.status]: status,
    [DOCUMENT_COMMENT_FIELDS.updatedAt]: updatedAt
  });
  meta.set(DOCUMENT_META_FIELDS.updatedAt, updatedAt);
};

const replaceProseMirrorBody = (fragment: Y.XmlFragment, blocks: DocumentBlock[]): void => {
  fragment.delete(0, fragment.length);
  fragment.insert(
    0,
    blocks.map((block) => createDocumentBlockFragmentElement(block))
  );
};

const createCommentShape = (comment: DocumentCommentRecord): DocumentCommentShape => ({
  [DOCUMENT_COMMENT_FIELDS.id]: comment.id,
  [DOCUMENT_COMMENT_FIELDS.body]: comment.body,
  [DOCUMENT_COMMENT_FIELDS.status]: comment.status,
  [DOCUMENT_COMMENT_FIELDS.anchorStart]: serializeRelativePosition(comment.anchor.start),
  [DOCUMENT_COMMENT_FIELDS.anchorEnd]: serializeRelativePosition(comment.anchor.end),
  [DOCUMENT_COMMENT_FIELDS.anchorBlockPreview]: comment.anchor.preview,
  [DOCUMENT_COMMENT_FIELDS.anchorSelectedText]: comment.anchor.selectedText ?? null,
  [DOCUMENT_COMMENT_FIELDS.authorName]: comment.authorName,
  [DOCUMENT_COMMENT_FIELDS.createdAt]: comment.createdAt,
  [DOCUMENT_COMMENT_FIELDS.updatedAt]: comment.updatedAt
});

const serializeRelativePosition = (position: DocumentRelativePositionJson): DocumentRelativePositionJson => ({
  type: position.type ? { ...position.type } : null,
  tname: position.tname,
  item: position.item ? { ...position.item } : null,
  assoc: position.assoc
});
