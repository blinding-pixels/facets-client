import type { DocumentCommentFilter } from "../../../../domains/document";
import type { DocumentCommentViewModel } from "../../types";
import { DocumentCommentItem } from "./DocumentCommentItem";

interface DocumentCommentsRailProps {
  commentFilter: DocumentCommentFilter;
  comments: DocumentCommentViewModel[];
  onJumpToAnchor: (commentId: string) => void;
  onRecoverAnchor?: (commentId: string) => void;
  onSetFilter: (filter: DocumentCommentFilter) => void;
  onToggleStatus?: (commentId: string) => void;
  openComments: number;
  resolvedComments: number;
  totalComments: number;
}

const filters: DocumentCommentFilter[] = ["open", "resolved", "all"];

export const DocumentCommentsRail = ({
  commentFilter,
  comments,
  onJumpToAnchor,
  onRecoverAnchor,
  onSetFilter,
  onToggleStatus,
  openComments,
  resolvedComments,
  totalComments
}: DocumentCommentsRailProps) => (
  <section className="paper-card grid content-start gap-sm p-md" aria-labelledby="document-comments-heading">
    <div className="grid gap-2xs">
      <h3 id="document-comments-heading" className="m-0 font-serif text-heading-3 tracking-heading">
        Comments
      </h3>
      <p className="m-0 text-body-sm text-text-secondary">
        {openComments} open • {resolvedComments} resolved • {totalComments} total
      </p>
    </div>

    <div className="flex flex-wrap items-center gap-2xs" role="group" aria-label="Comment filters">
      {filters.map((filter) => (
        <button
          key={filter}
          type="button"
          aria-pressed={commentFilter === filter}
          onClick={() => onSetFilter(filter)}
          className="ghost-button interactive-fold min-h-[calc(var(--space-lg)+var(--space-sm))] bg-surface-highest px-sm py-xs text-text"
        >
          {filter === "all" ? "All" : filter === "open" ? "Open" : "Resolved"}
        </button>
      ))}
    </div>

    {comments.length === 0 ? (
      <div className="widget-dropzone p-md text-text-secondary" role="status" aria-live="polite">
        No comments match the current filter.
      </div>
    ) : (
      <ul className="m-0 grid list-none gap-sm p-0" aria-label="Document comments">
        {comments.map((comment) => (
          <DocumentCommentItem
            key={comment.id}
            comment={comment}
            onJumpToAnchor={onJumpToAnchor}
            onRecoverAnchor={onRecoverAnchor}
            onToggleStatus={onToggleStatus}
          />
        ))}
      </ul>
    )}
  </section>
);
