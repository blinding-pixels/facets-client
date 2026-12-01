import { CalendarAgenda } from "../CalendarAgenda";
import { CalendarDayList } from "../CalendarDayList";
import { CalendarHeader } from "../CalendarHeader";
import { CalendarWeekNavigation } from "../CalendarWeekNavigation";
import type { CalendarViewModel } from "../../useCalendar";

interface CalendarViewProps {
  runtime: CalendarViewModel;
}

export const CalendarView = ({ runtime }: CalendarViewProps) => {
  const { projection } = runtime;

  return (
    <section
      className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby={`calendar-${runtime.context}-context calendar-${runtime.context}-heading`}
    >
      <CalendarHeader context={runtime.context} contextLabel={runtime.contextLabel} />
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
