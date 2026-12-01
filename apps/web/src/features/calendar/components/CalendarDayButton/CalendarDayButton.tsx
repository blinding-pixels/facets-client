import type { CalendarDayView } from "../../../../domains/calendar";

interface CalendarDayButtonProps {
  day: CalendarDayView;
  selected: boolean;
  onSelectDate: (dateKey: string) => void;
}

export const CalendarDayButton = ({ day, selected, onSelectDate }: CalendarDayButtonProps) => {
  const eventsLabel = `${day.events.length} event${day.events.length === 1 ? "" : "s"}`;
  const ariaLabel = [day.label, eventsLabel, day.isToday ? "Today" : null].filter(Boolean).join(", ");

  const className = [
    "grid min-h-[calc(var(--space-xl)+var(--space-xl)+var(--space-lg))] w-full items-start gap-2xs rounded-panel border border-border-muted p-sm text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring",
    selected ? "selected-ribbon" : day.isWeekend ? "bg-surface-container" : "bg-surface-low"
  ].filter(Boolean).join(" ");

  return (
    <button
      type="button"
      aria-current={selected ? "date" : undefined}
      aria-label={ariaLabel}
      className={className}
      onClick={() => onSelectDate(day.dateKey)}
    >
      <span>{day.label}</span>
      {day.isToday ? <strong className="text-label-sm text-text">Today</strong> : null}
      <small className="text-text-secondary">{day.events.length}</small>
    </button>
  );
};
