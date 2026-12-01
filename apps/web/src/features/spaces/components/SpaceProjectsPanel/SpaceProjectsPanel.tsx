import { operationalTodayItemsLabel } from "../../../shared-surfaces";
import type { SpaceProjectViewModel } from "../../types";

interface SpaceProjectsPanelProps {
  onNavigate: (href: string) => void;
  projects: SpaceProjectViewModel[];
}

const actionClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const SpaceProjectsPanel = ({ onNavigate, projects }: SpaceProjectsPanelProps) => (
  <section className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="space-projects-heading">
    <div className="flex items-center justify-between gap-md">
      <div>
        <h2 id="space-projects-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          Projects in this Space
        </h2>
      </div>
    </div>
    <ul className="m-0 mt-md grid list-none gap-sm p-0">
      {projects.map((project) => {
        const todayLabel = project.today ? operationalTodayItemsLabel(project.today) : null;
        return (
          <li key={project.id}>
            <button
              type="button"
              className={`${actionClassName} grid w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-sm`}
              aria-label={todayLabel ? `${project.name}, ${todayLabel}` : project.name}
              onClick={() => onNavigate(project.href)}
            >
              <span>{project.name}</span>
              {todayLabel ? <span className="text-label-sm text-text-secondary">{todayLabel}</span> : null}
            </button>
          </li>
        );
      })}
    </ul>
  </section>
);
