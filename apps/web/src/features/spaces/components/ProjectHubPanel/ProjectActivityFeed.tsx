import type { ProjectHubActivityType, ProjectHubState } from "../../types";
import { StatePanel } from "../states";

interface ProjectActivityFeedProps {
  activity: ProjectHubState["activity"];
  onNavigate: (href: string) => void;
  onSelectFilter: (filter: "all" | ProjectHubActivityType) => void;
}

const activityFilters: Array<{
  id: "all" | ProjectHubActivityType;
  label: string;
}> = [
  { id: "all", label: "All" },
  { id: "task", label: "Tasks" },
  { id: "event", label: "Events" },
  { id: "reminder", label: "Reminders" },
  { id: "document", label: "Documents" },
  { id: "file", label: "Files" }
];

export const ProjectActivityFeed = ({ activity, onNavigate, onSelectFilter }: ProjectActivityFeedProps) => {
  if (activity.unread && !activity.unread.reading) {
    return <StatePanel copy={activity.unread.copy} title="Timeline unavailable" />;
  }

  return (
    <section
      className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby="project-activity-heading"
    >
      <div className="flex flex-wrap items-start justify-between gap-sm">
        <div>
          <h3 id="project-activity-heading" className="m-0 text-heading-4">
            Project timeline
          </h3>
        </div>
        <div className="flex flex-wrap gap-xs" role="group" aria-label="Project timeline filters">
          {activityFilters.map((filter) => (
            <button
              key={filter.id}
              type="button"
              aria-pressed={activity.activeFilter === filter.id}
              className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm text-text-secondary hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              onClick={() => onSelectFilter(filter.id)}
            >
              {filter.label}
            </button>
          ))}
        </div>
      </div>
      {activity.filesUnread ? (
        <p className="m-0 text-text-secondary" role="status">
          {activity.filesUnread}
        </p>
      ) : null}
      {activity.unread ? (
        <p className="m-0 text-text-secondary" role="status" aria-live="polite">
          {activity.unread.copy}
        </p>
      ) : activity.clusters.length === 0 ? (
        <p
          className="m-0 rounded-control border border-dashed border-border-muted bg-surface-container p-md text-text-secondary"
          role="status"
          aria-live="polite"
        >
          Nothing on this Project's timeline matches this filter. Switch to All to see every item.
        </p>
      ) : (
        <ol
          aria-label="Project timeline"
          className="timeline-feed-scroll timeline-mast grid max-h-[36rem] list-none gap-sm overflow-y-auto p-0 pb-md"
        >
          {activity.clusters.flatMap((cluster) =>
            cluster.items.map((item, itemIndex) => (
              <li key={item.id}>
                <article
                  aria-label={`${item.itemType}: ${item.label}. ${item.timestampText}`}
                  className="timeline-entry-row grid gap-2xs rounded-control border border-border-muted bg-surface-container p-sm pb-sm"
                >
                  <span
                    className="timeline-entry-dot h-[var(--timeline-node-size)] w-[var(--timeline-node-size)] rounded-full border-2 border-surface bg-(--facet-teal)"
                    aria-hidden="true"
                  />
                  {itemIndex === 0 ? (
                    <h4
                      id={`project-activity-cluster-${cluster.id}`}
                      className="timeline-date-label py-xs text-label-sm font-bold text-text-secondary"
                    >
                      {cluster.label}
                    </h4>
                  ) : null}
                  <div className="flex flex-wrap items-start justify-between gap-sm">
                    <div className="min-w-0">
                      <p className="m-0 text-label-sm uppercase tracking-wide text-text-secondary">
                        {item.itemType}
                      </p>
                      <h5 className="m-0 truncate text-body-sm">{item.label}</h5>
                    </div>
                    <time className="shrink-0 text-label-sm text-text-secondary" dateTime={item.timestamp}>
                      {item.timestampText}
                    </time>
                  </div>
                  {item.routePath ? (
                    <button
                      type="button"
                      className="justify-self-start rounded-control border border-border-muted bg-surface px-xs py-2xs text-label-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                      onClick={() => onNavigate(item.routePath!)}
                    >
                      Open {item.itemType}
                    </button>
                  ) : null}
                </article>
              </li>
            ))
          )}
        </ol>
      )}
    </section>
  );
};
