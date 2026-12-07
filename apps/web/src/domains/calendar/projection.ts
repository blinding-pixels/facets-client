import type { SpaceOperationalDaysDto } from "@facets/contracts";
import { currentDateTimeDisplay, formatDateTimeInDisplay, formatDaySpan } from "../date-time";
import { calendarAllDayLabel } from "./eventSchedule";
import type { CalendarDayView, CalendarEventDraft, CalendarProjection, CalendarScope } from "./types";

const calendarDate = (dateKey: string): Date => {
  const [year, month, day] = dateKey.split("-").map(Number);
  return new Date(Date.UTC(year, month - 1, day, 12));
};

const calendarDateLabel = (date: Date, options: Intl.DateTimeFormatOptions): string =>
  date.toLocaleDateString(undefined, { ...options, timeZone: "UTC" });

const formatWeekRangeLabel = (start: Date, end: Date): string => {
  const startMonthDay = calendarDateLabel(start, { month: "short", day: "numeric" });
  const endMonthDay = calendarDateLabel(end, { month: "short", day: "numeric" });
  const endDay = calendarDateLabel(end, { day: "numeric" });

  if (start.getUTCFullYear() !== end.getUTCFullYear()) {
    const startWithYear = calendarDateLabel(start, { month: "short", day: "numeric", year: "numeric" });
    const endWithYear = calendarDateLabel(end, { month: "short", day: "numeric", year: "numeric" });
    return `${startWithYear}–${endWithYear}`;
  }

  if (start.getUTCMonth() === end.getUTCMonth()) {
    return `${startMonthDay}–${endDay}, ${end.getUTCFullYear()}`;
  }

  return `${startMonthDay}–${endMonthDay}, ${end.getUTCFullYear()}`;
};

const recordKey = (spaceId: string | null | undefined, recordId: string): string => JSON.stringify([spaceId, recordId]);

export const projectCalendarWeek = (
  week: SpaceOperationalDaysDto,
  events: readonly CalendarEventDraft[],
  selectedDateKey: string | null,
  scope: CalendarScope
): CalendarProjection => {
  const display = { ...currentDateTimeDisplay(), timeZone: week.timeZone };
  const time = (at: string) => formatDateTimeInDisplay(display, new Date(at), { hour: "numeric", minute: "2-digit" });
  const records = new Map(
    events
      .filter((event) => scope === "all" || event.relevance === "relevant")
      .map((event) => [recordKey(event.spaceId, event.id), event])
  );
  const days: CalendarDayView[] = week.days.map((day) => {
    const date = calendarDate(day.date);
    return {
      dateKey: day.date,
      label: calendarDateLabel(date, { weekday: "short", month: "short", day: "numeric" }),
      isToday: day.relative === "today",
      isWeekend: display.weekendDays.includes(date.getUTCDay()),
      events: day.items.flatMap((item) => {
        const event = item.kind === "event" ? records.get(recordKey(item.spaceId, item.recordId)) : undefined;
        if (!event) {
          return [];
        }
        const allDay = event.allDay && !event.recurrenceText ? calendarAllDayLabel(event.allDay) : "All day";
        return [{
          id: item.id,
          recordId: event.id,
          spaceId: event.spaceId ?? null,
          title: event.title,
          recurrenceText: item.repeats,
          occurrence: item.occurrence,
          timeLabel: formatDaySpan(item.at, item.endsAt, time) ?? allDay,
          location: event.location ?? null,
          contextLabel: event.projectName ?? event.spaceName ?? "Calendar",
          assignees: event.assignees ?? []
        }];
      })
    };
  });
  const selectedDay = days.find((day) => day.dateKey === selectedDateKey) ?? days.find((day) => day.isToday) ?? days[0];
  return {
    selectedDateKey: selectedDay.dateKey,
    weekLabel: formatWeekRangeLabel(calendarDate(days[0].dateKey), calendarDate(days[days.length - 1].dateKey)),
    days,
    selectedDay,
    previous: week.previous,
    next: week.next
  };
};
