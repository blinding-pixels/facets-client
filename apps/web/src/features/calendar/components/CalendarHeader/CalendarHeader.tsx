import type { CalendarContext } from "../../../../domains/calendar";

interface CalendarHeaderProps {
  context: CalendarContext;
  contextLabel: string;
}

export const CalendarHeader = ({ context, contextLabel }: CalendarHeaderProps) => (
  <div className="flex items-center justify-between gap-sm">
    <div>
      <p id={`calendar-${context}-context`} className="m-0 text-label-sm font-bold text-text-secondary">
        {contextLabel}
      </p>
      <h2 id={`calendar-${context}-heading`} className="m-0 font-serif text-heading-3 tracking-heading">Calendar</h2>
    </div>
  </div>
);
