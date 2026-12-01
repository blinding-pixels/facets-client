import { useId } from "react";

interface StatePanelProps {
  actionLabel?: string;
  copy: string;
  onAction?: () => void;
  title: string;
}

export const StatePanel = ({ actionLabel, copy, onAction, title }: StatePanelProps) => {
  const headingId = useId();

  return (
    <section className="rounded-panel border border-border-muted bg-surface-container p-md shadow-soft-subtle" aria-labelledby={headingId}>
      <div className="flex flex-wrap items-start justify-between gap-md">
        <div>
          <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
            {title}
          </h2>
          <p className="mb-0 mt-sm text-text-secondary">{copy}</p>
        </div>
        {actionLabel && onAction ? (
          <button
            type="button"
            className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            onClick={onAction}
          >
            {actionLabel}
          </button>
        ) : null}
      </div>
    </section>
  );
};
