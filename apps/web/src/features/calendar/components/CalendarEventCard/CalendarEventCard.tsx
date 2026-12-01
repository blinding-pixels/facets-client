import type { CalendarEventView } from "../../../../domains/calendar";

interface CalendarEventCardProps {
  event: CalendarEventView;
}

export const CalendarEventCard = ({ event }: CalendarEventCardProps) => {
  const timeLabel = event.timeLabel || "Time not set";

  return (
    <article className="grid w-full gap-2xs rounded-panel border border-border-muted bg-surface-low p-sm text-left text-text">
      <span className="text-label-sm text-text-secondary">{timeLabel}</span>
      <span className="font-bold">{event.title}</span>
      {event.recurrenceText ? <span className="text-label-sm text-text-secondary">{event.recurrenceText}</span> : null}
      <span className="text-label-sm text-text-secondary">{event.contextLabel}</span>
      {event.location ? <span className="text-label-sm text-text-secondary">{event.location}</span> : null}
    </article>
  );
};
