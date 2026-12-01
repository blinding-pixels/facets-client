export const DOCUMENT_SCHEMA_VERSION = 1;

export const DOCUMENT_COLLECTIONS = {
  meta: "document.meta",
  prosemirror: "document.prosemirror",
  comments: "document.comments"
} as const;

export const DOCUMENT_META_FIELDS = {
  title: "title",
  updatedAt: "updatedAt"
} as const;

export const DOCUMENT_COMMENT_FIELDS = {
  id: "id",
  body: "body",
  status: "status",
  anchorStart: "anchorStart",
  anchorEnd: "anchorEnd",
  anchorBlockPreview: "anchorBlockPreview",
  anchorSelectedText: "anchorSelectedText",
  authorName: "authorName",
  createdAt: "createdAt",
  updatedAt: "updatedAt"
} as const;
