import type { QuickThought } from "../types";
import { QuickThoughtsEmptyState } from "../QuickThoughtsEmptyState";

interface QuickThoughtListProps {
  onDismissThought?: (thoughtId: string) => void;
  thoughts: QuickThought[];
}

export const QuickThoughtList = ({ onDismissThought, thoughts }: QuickThoughtListProps) => {
  if (thoughts.length === 0) {
    return <QuickThoughtsEmptyState />;
  }

  return (
    <ul aria-label="Quick thoughts list" className="m-0 grid list-none gap-xs p-0">
      {thoughts.map((thought) => (
        <li key={thought.id}>
          <article aria-label={`${thought.text}, ${thought.createdAtText}`} className="paper-dogear grid gap-2xs rounded-control border border-border-muted bg-surface-low p-sm">
            <p className="m-0">{thought.text}</p>
            <span className="text-label-xs text-text-secondary">{thought.createdAtText}</span>
            {onDismissThought ? (
              <button
                type="button"
                aria-label={`Dismiss quick thought: ${thought.text}`}
                onClick={() => onDismissThought(thought.id)}
                className="justify-self-start focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              >
                Dismiss
              </button>
            ) : null}
          </article>
        </li>
      ))}
    </ul>
  );
};
