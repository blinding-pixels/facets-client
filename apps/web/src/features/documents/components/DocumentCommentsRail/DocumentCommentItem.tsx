import type { DocumentCommentViewModel } from "../../types";

interface DocumentCommentItemProps {
  comment: DocumentCommentViewModel;
  onJumpToAnchor: (commentId: string) => void;
  onRecoverAnchor?: (commentId: string) => void;
  onToggleStatus?: (commentId: string) => void;
}

export const DocumentCommentItem = ({
  comment,
  onJumpToAnchor,
  onRecoverAnchor,
  onToggleStatus
}: DocumentCommentItemProps) => (
  <li className="grid gap-sm rounded-control border border-border-muted bg-surface-highest p-sm">
    <div className="flex items-start justify-between gap-sm">
      <div className="grid gap-2xs">
        <p className="m-0 text-label-sm font-bold text-text-secondary">{comment.authorName}</p>
        <p className="m-0 text-body-sm text-text">{comment.body}</p>
      </div>
      <p className="m-0 text-label-sm text-text-secondary">{comment.status === "open" ? "Open" : "Resolved"}</p>
    </div>
    <p className="m-0 text-label-sm text-text-secondary">
      {comment.anchor.selectedText ? `"${comment.anchor.selectedText}"` : comment.anchor.preview}
    </p>
    {comment.anchorResolution === "unresolved" ? (
      <p className="m-0 rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-danger" role="status">
        Comment's text was deleted
      </p>
    ) : null}
    <div className="flex flex-wrap items-center gap-sm">
      <button
        type="button"
        onClick={() => onJumpToAnchor(comment.id)}
        className="min-h-[calc(var(--space-lg)+var(--space-sm))] rounded-control border border-border-muted bg-surface px-sm py-xs text-text"
        aria-label={
          comment.anchorResolution === "resolved"
            ? `Go to the text for comment: ${comment.body}`
            : `Jump to document start for unresolved comment anchor: ${comment.body}`
        }
      >
        {comment.anchorResolution === "resolved" ? "Jump to anchor" : "Jump to start"}
      </button>
      {onRecoverAnchor && comment.anchorResolution === "unresolved" ? (
        <button
          type="button"
          onClick={() => onRecoverAnchor(comment.id)}
          className="min-h-[calc(var(--space-lg)+var(--space-sm))] rounded-control border border-border-muted bg-surface px-sm py-xs text-text"
          aria-label={`Reattach comment: ${comment.body}`}
        >
          Recover anchor
        </button>
      ) : null}
      {onToggleStatus ? (
      <button
        type="button"
        onClick={() => onToggleStatus(comment.id)}
        className="min-h-[calc(var(--space-lg)+var(--space-sm))] rounded-control border border-border-muted bg-surface px-sm py-xs text-text"
        aria-label={
          comment.status === "open"
            ? `Resolve comment from ${comment.authorName}: ${comment.body}`
            : `Reopen comment from ${comment.authorName}: ${comment.body}`
        }
      >
        {comment.status === "open" ? "Resolve" : "Reopen"}
      </button>
      ) : null}
    </div>
  </li>
);
