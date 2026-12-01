import type { CalendarDayView } from "../../../../domains/calendar";
import { CalendarDayButton } from "../CalendarDayButton";

interface CalendarDayListProps {
  contextLabel: string;
  days: CalendarDayView[];
  selectedDateKey: string;
  onSelectDate: (dateKey: string) => void;
}

export const CalendarDayList = ({ contextLabel, days, selectedDateKey, onSelectDate }: CalendarDayListProps) => (
  <ol className="m-0 grid list-none grid-cols-7 gap-xs p-0" aria-label={`${contextLabel} week`}>
    {days.map((day) => (
      <li key={day.dateKey}>
        <CalendarDayButton day={day} selected={day.dateKey === selectedDateKey} onSelectDate={onSelectDate} />
      </li>
    ))}
  </ol>
);
