import type { HomeDailyBriefTypeFilterId, HomeDailyBriefTypeFilters } from "../../../../domains/home-dashboard";

interface DailyBriefTypeFiltersProps {
  filters: HomeDailyBriefTypeFilters;
  onToggleFilter: (filterId: HomeDailyBriefTypeFilterId) => void;
}

const filterLabels: Array<{ id: HomeDailyBriefTypeFilterId; label: string }> = [
  { id: "calendar", label: "Calendar" },
  { id: "tasks", label: "Tasks" },
  { id: "reminders", label: "Reminders" }
];

export const DailyBriefTypeFilters = ({ filters, onToggleFilter }: DailyBriefTypeFiltersProps) => (
  <fieldset className="m-0 flex flex-wrap justify-end gap-xs border-0 p-0">
    <legend className="sr-only">Daily brief type filters</legend>
    {filterLabels.map((filter) => (
      <label
        key={filter.id}
        className="inline-flex items-center gap-2xs rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm"
      >
        <input
          checked={filters[filter.id]}
          className="accent-[var(--color-accent)]"
          onChange={() => onToggleFilter(filter.id)}
          type="checkbox"
        />
        {filter.label}
      </label>
    ))}
  </fieldset>
);
