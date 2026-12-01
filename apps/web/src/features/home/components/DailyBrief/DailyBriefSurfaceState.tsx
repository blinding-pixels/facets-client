interface DailyBriefSurfaceStateProps {
  title: string;
  detail: string;
  onRetry?: () => void;
}

export const DailyBriefSurfaceState = ({ title, detail, onRetry }: DailyBriefSurfaceStateProps) => (
  <div className="grid min-h-[calc(var(--space-xl)+var(--space-lg))] place-items-center rounded-panel bg-surface-highest px-md py-lg text-center ring-1 ring-inset ring-border-muted">
    <div className="grid justify-items-center gap-xs">
      <p className="m-0 font-bold">{title}</p>
      <p className="m-0 text-label-sm text-text-secondary">{detail}</p>
      {onRetry ? (
        <button type="button" className="button-secondary" onClick={onRetry}>
          Try again
        </button>
      ) : null}
    </div>
  </div>
);

interface DailyBriefIncompleteReadProps {
  readingSpaceNames: string[];
  unreadableSpaceNames: string[];
  onRetry: (() => void) | null;
}

export const DailyBriefIncompleteRead = ({
  readingSpaceNames,
  unreadableSpaceNames,
  onRetry
}: DailyBriefIncompleteReadProps) => {
  const missingCount = readingSpaceNames.length + unreadableSpaceNames.length;
  return (
    <div className="grid justify-items-start gap-2xs rounded-control border border-border-muted bg-surface-highest px-sm py-xs">
      <p className="m-0 text-label-sm font-bold">
        {missingCount === 1 ? "1 Space isn't included" : `${missingCount} Spaces aren't included`}
      </p>
      {readingSpaceNames.length > 0 ? (
        <p className="m-0 text-label-sm text-text-secondary">Still reading {readingSpaceNames.join(", ")}.</p>
      ) : null}
      {unreadableSpaceNames.length > 0 ? (
        <p className="m-0 text-label-sm text-text-secondary">
          Facets couldn&apos;t read Calendar, Tasks, and Reminders from {unreadableSpaceNames.join(", ")}.
        </p>
      ) : null}
      {onRetry ? (
        <button type="button" className="button-secondary" onClick={onRetry}>
          Try again
        </button>
      ) : null}
    </div>
  );
};
