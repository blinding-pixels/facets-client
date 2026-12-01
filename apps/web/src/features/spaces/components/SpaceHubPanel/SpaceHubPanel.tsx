import type { SpaceRollupProjection } from "../../../../domains/space-rollup";

interface SpaceHubPanelProps {
  rollup: SpaceRollupProjection;
  spaceName: string;
}

export const SpaceHubPanel = ({ rollup, spaceName }: SpaceHubPanelProps) => (
  <section className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="space-hub-heading">
    <div className="flex flex-wrap items-end justify-between gap-md">
      <div>
        <h2 id="space-hub-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          {spaceName}
        </h2>
      </div>
      <p className="m-0 text-label-sm text-text-secondary">{rollup.summary}</p>
    </div>
    <div className="grid gap-sm [grid-template-columns:repeat(auto-fit,minmax(12rem,1fr))]">
      {rollup.metrics.map((metric) => (
        <article key={metric.id} className="rounded-control border border-border-muted bg-surface-highest p-sm">
          <p className="m-0 text-label-sm font-bold uppercase tracking-wide text-text-secondary">{metric.label}</p>
          <p className="mb-0 mt-xs font-serif text-heading-3 tracking-heading">{metric.value}</p>
        </article>
      ))}
    </div>
  </section>
);
