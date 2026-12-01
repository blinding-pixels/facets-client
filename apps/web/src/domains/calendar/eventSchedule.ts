import { displayTimeZone, formatDisplayDate } from "../date-time";
import type { SpaceOperationalEventScheduleDto } from "@facets/contracts";
import { localDateStart, relativeDateTimeLabel, relativeDayLabel } from "../home-read-model";
import type { CalendarAllDaySpan, CalendarEventDraft } from "./types";

export interface CalendarEventWindow {
  readonly start: string;
  readonly end: string;
  readonly timezone: string;
  readonly allDay: CalendarAllDaySpan | null;
}

export const calendarEventWindow = (
  schedule: SpaceOperationalEventScheduleDto
): CalendarEventWindow | null => {
  if (schedule.kind === "at") {
    return {
      start: schedule.startAt,
      end: schedule.endAt ?? schedule.startAt,
      timezone: schedule.timezone ?? "UTC",
      allDay: null
    };
  }
  const start = localDateStart(schedule.startDate);
  const end = localDateStart(schedule.endDate, 1);
  if (!start || !end) {
    return null;
  }
  return {
    start: start.toISOString(),
    end: end.toISOString(),
    timezone: displayTimeZone(),
    allDay: { startDate: schedule.startDate, endDate: schedule.endDate }
  };
};

const shortDate = (date: string): string =>
  ((start) => (start ? formatDisplayDate(start, { month: "short", day: "numeric" }) : date))(
    localDateStart(date)
  );

export const calendarAllDayLabel = (allDay: CalendarAllDaySpan): string =>
  allDay.endDate === allDay.startDate ? "All day" : `All day, until ${shortDate(allDay.endDate)}`;

export const calendarEventWhenLabel = (event: CalendarEventDraft, referenceDate: Date): string | null => {
  if (!event.allDay) {
    return relativeDateTimeLabel(event.start, referenceDate);
  }
  const day = localDateStart(event.allDay.startDate);
  return day ? `${relativeDayLabel(day, referenceDate)} · ${calendarAllDayLabel(event.allDay)}` : null;
};
