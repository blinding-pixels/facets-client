import { useMemo, useState } from "react";
import type { SpaceTimelineItemType, SpaceTimelineItemViewModel } from "../../types";
import type { SharedSurfaceUnreadNotice } from "../../../shared-surfaces";
import { StatePanel } from "../states";

interface SpaceTimelinePanelProps {
  state: {
    items: SpaceTimelineItemViewModel[];
    unread: SharedSurfaceUnreadNotice | null;
  };
}

const filters: Array<{ id: "all" | SpaceTimelineItemType; label: string }> = [
  { id: "all", label: "All" },
  { id: "task", label: "Tasks" },
  { id: "event", label: "Events" },
  { id: "reminder", label: "Reminders" }
];

export const SpaceTimelinePanel = ({ state }: SpaceTimelinePanelProps) => {
  const [activeFilter, setActiveFilter] = useState<(typeof filters)[number]["id"]>("all");
  const visibleItems = useMemo(
    () =>
      state.items.filter((item) => activeFilter === "all" || item.itemType === activeFilter),
    [activeFilter, state.items]
  );

  if (state.unread && !state.unread.reading) {
    return <StatePanel copy={state.unread.copy} title="Timeline unavailable" />;
  }

  return (
    <section className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="space-timeline-heading">
      <div className="flex flex-wrap items-start justify-between gap-sm">
        <div>
          <h2 id="space-timeline-heading" className="m-0 font-serif text-heading-3 tracking-heading">
            Timeline
          </h2>
        </div>
        <div className="flex flex-wrap gap-xs" role="group" aria-label="Timeline filters">
          {filters.map((filter) => (
            <button
              key={filter.id}
              type="button"
              className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm text-text-secondary"
              aria-pressed={activeFilter === filter.id}
              onClick={() => setActiveFilter(filter.id)}
            >
              {filter.label}
            </button>
          ))}
        </div>
      </div>
      {state.unread ? (
        <p className="m-0 text-text-secondary" role="status">{state.unread.copy}</p>
      ) : visibleItems.length === 0 ? (
        <p className="m-0 text-text-secondary">No timeline records match the current filter.</p>
      ) : (
        <ol className="m-0 grid gap-sm p-0" aria-label="Space timeline">
          {visibleItems.map((item) => (
            <li key={item.id} className="list-none rounded-control border border-border-muted bg-surface-container p-sm">
              <div className="flex flex-wrap items-center justify-between gap-sm">
                <div>
                  <p className="m-0 text-label-sm uppercase tracking-wide text-text-secondary">{item.itemType}</p>
                  <p className="m-0 font-bold text-text">{item.label}</p>
                </div>
                <p className="m-0 text-label-sm text-text-secondary">{item.timestampText}</p>
              </div>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
};
