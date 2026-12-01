import type { HomeDailyBriefProjection } from "../../../../domains/home-dashboard";
import { FacetsIcon, type FacetsIconName } from "../../../../ui/primitives/FacetsIcon";

interface DailyBriefTotalsProps {
  projection: HomeDailyBriefProjection;
}

export const DailyBriefTotals = ({ projection }: DailyBriefTotalsProps) => {
  const backlogLabel = projection.counts.backlog === 1 ? "item" : "items";
  const totals: {
    count: number;
    iconName: FacetsIconName;
    label: string;
  }[] = [
    {
      count: projection.counts.events,
      iconName: "calendar",
      label: projection.counts.events === 1 ? "calendar event" : "calendar events"
    },
    {
      count: projection.counts.tasks,
      iconName: "tasks",
      label: projection.counts.tasks === 1 ? "task" : "tasks"
    },
    {
      count: projection.counts.reminders,
      iconName: "alarm",
      label: projection.counts.reminders === 1 ? "reminder" : "reminders"
    }
  ];

  return (
    <div className="flex flex-wrap justify-end gap-xs" role="group" aria-label="Daily brief totals">
      {totals.map((total) => (
        <span
          key={total.iconName}
          role="img"
          className="inline-flex items-center gap-2xs rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm text-text-secondary"
          aria-label={`${total.count} ${total.label}`}
        >
          <FacetsIcon name={total.iconName} />
          <span aria-hidden="true">{total.count}</span>
        </span>
      ))}
      <strong className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs">
        Backlog {projection.counts.backlog} {backlogLabel}
      </strong>
    </div>
  );
};
