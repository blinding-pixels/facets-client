import { CalendarAgenda } from "../CalendarAgenda";
import { CalendarDayList } from "../CalendarDayList";
import { CalendarWeekNavigation } from "../CalendarWeekNavigation";
import type { ReactNode } from "react";
import type { CalendarViewModel } from "../../useCalendar";

interface CalendarViewProps {
  children?: ReactNode;
  runtime: CalendarViewModel;
}

export const CalendarView = ({ children, runtime }: CalendarViewProps) => {
  const { projection } = runtime;

  return (
    <section
      className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-label={`${runtime.contextLabel} calendar`}
    >
      {children}
      {projection ? (
        <>
          <CalendarWeekNavigation contextLabel={runtime.contextLabel} weekLabel={projection.weekLabel} onShiftWeek={runtime.shiftWeek} />
          <CalendarDayList
            contextLabel={runtime.contextLabel}
            days={projection.days}
            selectedDateKey={projection.selectedDateKey}
            onSelectDate={runtime.selectDate}
          />
          <CalendarAgenda selectedDay={projection.selectedDay} />
        </>
      ) : runtime.weekFailed ? (
        <p role="status">Couldn't read this week</p>
      ) : null}
    </section>
  );
};
