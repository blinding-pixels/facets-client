import type { DocumentCommentRecord } from "./types";

export type DocumentCommentFilter = "all" | "open" | "resolved";

export const selectDocumentCommentsByFilter = (
  comments: DocumentCommentRecord[],
  filter: DocumentCommentFilter
): DocumentCommentRecord[] => {
  if (filter === "all") {
    return comments;
  }

  return comments.filter((comment) => comment.status === filter);
};
