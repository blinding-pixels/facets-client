import type { StreamProjection, StreamSortMode, StreamTypeFilter } from "../../../../domains/stream";
import { HomeStreamEmptyState } from "./HomeStreamEmptyState";
import { HomeStreamItem } from "./HomeStreamItem";

interface StreamSpaceOption {
  id: string;
  label: string;
}

interface HomeStreamViewProps {
  projection: StreamProjection;
  onFilterChange?: (filter: StreamTypeFilter) => void;
  onOpenItem?: (itemId: string) => void;
  onSortModeChange?: (sortMode: StreamSortMode) => void;
  onSpaceChange: (spaceId: string | null) => void;
  selectedSpaceId: string | null;
  spaceOptions?: StreamSpaceOption[];
}

const streamFilters: Array<{ id: StreamTypeFilter; label: string }> = [
  { id: "all", label: "All" },
  { id: "tasks", label: "Tasks" },
  { id: "events", label: "Events" },
  { id: "reminders", label: "Reminders" }
];

const streamSortModes: Array<{ id: StreamSortMode; label: string }> = [
  { id: "due", label: "By due date" },
  { id: "updated", label: "By last updated" }
];

const streamFilterButtonBaseClassName =
  "min-h-[calc(var(--space-xl)+var(--space-sm))] rounded-control border border-transparent px-sm py-xs font-bold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const streamFilterButtonClassName = `${streamFilterButtonBaseClassName} bg-surface-low text-text-secondary`;
const activeStreamFilterButtonClassName = `${streamFilterButtonBaseClassName} selected-ribbon`;

export const HomeStreamView = ({
  projection,
  onFilterChange,
  onOpenItem,
  onSortModeChange,
  onSpaceChange,
  selectedSpaceId,
  spaceOptions = []
}: HomeStreamViewProps) => {
  const selectValue = selectedSpaceId ?? "all";

  return (
    <section className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="home-stream-heading">
      <div className="flex items-center justify-between gap-sm">
        <div>
          <h2 id="home-stream-heading" className="m-0 font-serif text-heading-3 tracking-heading">Timeline across your Spaces</h2>
        </div>
        <p className="m-0 rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text-secondary" aria-label={`${projection.totalItems} Timeline items`}>
          {projection.totalItems} items
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-xs" role="group" aria-label="Timeline filters">
        {streamFilters.map((filter) => (
          <button
            key={filter.id}
            type="button"
            className={projection.filter === filter.id ? activeStreamFilterButtonClassName : streamFilterButtonClassName}
            aria-pressed={projection.filter === filter.id}
            onClick={() => onFilterChange?.(filter.id)}
          >
            {filter.label}
          </button>
        ))}
      </div>

      <div className="flex flex-wrap items-center gap-xs">
        <div className="flex flex-wrap items-center gap-xs" role="group" aria-label="Timeline sort">
          {streamSortModes.map((sortMode) => (
            <button
              key={sortMode.id}
              type="button"
              className={projection.sortMode === sortMode.id ? activeStreamFilterButtonClassName : streamFilterButtonClassName}
              aria-pressed={projection.sortMode === sortMode.id}
              onClick={() => onSortModeChange?.(sortMode.id)}
            >
              {sortMode.label}
            </button>
          ))}
        </div>

        <label className="m-0 text-label-sm font-bold text-text-secondary">
          <span className="sr-only">Filter Timeline by Space</span>
          <select
            className="rounded-control border border-border-muted bg-surface px-xs py-2xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            aria-label="Filter Timeline by Space"
            value={selectValue}
            onChange={(event) => onSpaceChange(event.currentTarget.value === "all" ? null : event.currentTarget.value)}
          >
            <option value="all">All spaces</option>
            {spaceOptions.map((space) => (
              <option key={space.id} value={space.id}>
                {space.label}
              </option>
            ))}
          </select>
        </label>
      </div>

      {projection.items.length === 0 ? (
        <HomeStreamEmptyState />
      ) : (
        <ul className="m-0 grid list-none gap-xs p-0" aria-label="Timeline items">
          {projection.items.map((item) => (
            <li key={item.id}>
              <HomeStreamItem item={item} onOpenItem={onOpenItem} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
};
