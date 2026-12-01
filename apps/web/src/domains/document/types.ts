export type DocumentBlockKind = "paragraph" | "heading" | "codeBlock";
export type DocumentCommentStatus = "open" | "resolved";

export interface DocumentRelativePositionId {
  client: number;
  clock: number;
}

export interface DocumentRelativePositionJson {
  type: DocumentRelativePositionId | null;
  tname: string | null;
  item: DocumentRelativePositionId | null;
  assoc?: number;
}

export interface DocumentBlock {
  id: string;
  kind: DocumentBlockKind;
  text: string;
  level?: number;
  language?: string | null;
}

export interface DocumentCommentAnchor {
  start: DocumentRelativePositionJson;
  end: DocumentRelativePositionJson;
  preview: string;
  selectedText: string | null;
}

export interface DocumentCommentRecord {
  id: string;
  body: string;
  status: DocumentCommentStatus;
  anchor: DocumentCommentAnchor;
  authorName: string;
  createdAt: string;
  updatedAt: string;
}

export interface DocumentRecord {
  title: string;
  updatedAt: string | null;
  blocks: DocumentBlock[];
  comments: DocumentCommentRecord[];
}

export interface DocumentProjection {
  title: string;
  updatedAt: string | null;
  blocks: DocumentBlock[];
  plainText: string;
  comments: DocumentCommentRecord[];
  totalComments: number;
  openComments: number;
  resolvedComments: number;
}
