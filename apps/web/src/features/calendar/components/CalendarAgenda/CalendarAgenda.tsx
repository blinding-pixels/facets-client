import type { CalendarDayView } from "../../../../domains/calendar";
import { CalendarEmptyState } from "../CalendarEmptyState";
import { CalendarEventCard } from "../CalendarEventCard";

interface CalendarAgendaProps {
  selectedDay: CalendarDayView;
}

export const CalendarAgenda = ({ selectedDay }: CalendarAgendaProps) => (
  <div aria-live="polite">
    <h2 className="mb-sm text-heading-4">{selectedDay.label}</h2>
    {selectedDay.events.length === 0 ? (
      <CalendarEmptyState dayLabel={selectedDay.label} />
    ) : (
      <ul className="m-0 grid list-none gap-xs p-0">
        {selectedDay.events.map((event) => (
          <li key={event.id}>
            <CalendarEventCard event={event} />
          </li>
        ))}
      </ul>
    )}
  </div>
);
