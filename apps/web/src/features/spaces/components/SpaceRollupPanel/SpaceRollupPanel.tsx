import type { SpaceRollupProjection } from "../../../../domains/space-rollup";

interface SpaceRollupPanelProps {
  rollup: SpaceRollupProjection;
}

const badgeClassNames: Record<string, string> = {
  event: "bg-(--facet-indigo) text-on-primary",
  reminder: "bg-(--facet-moss) text-on-primary",
  task: "bg-(--facet-persimmon) text-on-primary"
};

export const SpaceRollupPanel = ({ rollup }: SpaceRollupPanelProps) => (
  <section className="rounded-panel border border-border-muted bg-surface-container p-md shadow-soft-subtle" aria-labelledby="space-rollup-heading">
    <p className="sr-only" role="status" aria-live="polite">
      {spaceRollupStatusText(rollup)}
    </p>
    <div className="flex items-center justify-between gap-md">
      <div>
        <h2 id="space-rollup-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          Active work across Projects
        </h2>
      </div>
    </div>
    {rollup.unreadReason ? (
      <p className="mb-0 mt-sm text-text-secondary">
        {rollup.unreadReason}
      </p>
    ) : rollup.highlights.length === 0 ? (
      <p className="mb-0 mt-sm text-text-secondary">
        No highlights yet.
      </p>
    ) : (
      <ul className="m-0 mt-md grid list-none gap-sm p-0" aria-label="Space roll-up highlights">
        {rollup.highlights.map((highlight) => (
          <li key={highlight.id} className="rounded-control border border-border-muted bg-surface p-sm">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <div>
                <p className="m-0 font-bold text-text">{highlight.title}</p>
                <p className="mb-0 mt-2xs text-label-sm text-text-secondary">
                  {highlight.projectName} • {highlight.detail}
                </p>
              </div>
              <span className={`rounded-full px-sm py-2xs text-label-sm font-bold ${badgeClassNames[highlight.kind]}`}>
                {highlight.kind}
              </span>
            </div>
          </li>
        ))}
      </ul>
    )}
  </section>
);

const spaceRollupStatusText = (rollup: SpaceRollupProjection): string => {
  if (rollup.unreadReason) {
    return `Space roll-up unavailable. ${rollup.unreadReason}`;
  }
  if (rollup.highlights.length === 0) {
    return "Space roll-up has no Project highlights ready.";
  }
  return `Space roll-up showing ${rollup.highlights.length} Project highlight${
    rollup.highlights.length === 1 ? "" : "s"
  }.`;
};
