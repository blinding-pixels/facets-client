export type DisplayHourCycle = "h12" | "h23";

export interface DateTimeDisplay {
  readonly timeZone: string | null;
  readonly hourCycle: DisplayHourCycle | null;
  readonly weekStartsOn: number;
  readonly weekendDays: readonly number[];
}

export interface ZonedDateParts {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
  readonly weekday: number;
}

export const deviceTimeZone = (): string =>
  Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";

export const DEFAULT_DATE_TIME_DISPLAY: DateTimeDisplay = {
  timeZone: null,
  hourCycle: null,
  weekStartsOn: 1,
  weekendDays: [0, 6],
};

let currentDisplay = DEFAULT_DATE_TIME_DISPLAY;

const sameDisplay = (left: DateTimeDisplay, right: DateTimeDisplay): boolean =>
  left.timeZone === right.timeZone
  && left.hourCycle === right.hourCycle
  && left.weekStartsOn === right.weekStartsOn
  && left.weekendDays.length === right.weekendDays.length
  && left.weekendDays.every((day, index) => right.weekendDays[index] === day);

export const currentDateTimeDisplay = (): DateTimeDisplay => currentDisplay;

export const displayTimeZone = (): string => currentDisplay.timeZone ?? deviceTimeZone();

export const publishDateTimeDisplay = (next: DateTimeDisplay): boolean => {
  if (sameDisplay(currentDisplay, next)) {
    return false;
  }
  currentDisplay = next;
  return true;
};

const partsFormatters = new Map<string, Intl.DateTimeFormat>();
const WEEKDAY_INDEX: Record<string, number> = { Sun: 0, Mon: 1, Tue: 2, Wed: 3, Thu: 4, Fri: 5, Sat: 6 };

const partsFormatter = (timeZone: string): Intl.DateTimeFormat => {
  let formatter = partsFormatters.get(timeZone);
  if (!formatter) {
    formatter = new Intl.DateTimeFormat("en-US", {
      timeZone,
      year: "numeric",
      month: "numeric",
      day: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
      weekday: "short",
      hourCycle: "h23",
    });
    partsFormatters.set(timeZone, formatter);
  }
  return formatter;
};

export const zonedDateParts = (date: Date): ZonedDateParts => {
  const parts: Record<string, string> = {};
  for (const part of partsFormatter(displayTimeZone()).formatToParts(date)) {
    parts[part.type] = part.value;
  }
  return {
    year: Number(parts.year),
    month: Number(parts.month),
    day: Number(parts.day),
    hour: Number(parts.hour) % 24,
    minute: Number(parts.minute),
    second: Number(parts.second),
    weekday: WEEKDAY_INDEX[parts.weekday] ?? 0,
  };
};

const zoneOffsetMs = (instant: number): number => {
  const parts = zonedDateParts(new Date(instant));
  const wallClock = Date.UTC(parts.year, parts.month - 1, parts.day, parts.hour, parts.minute, parts.second);
  return wallClock - Math.floor(instant / 1000) * 1000;
};

export const zonedInstant = (year: number, month: number, day: number, hour = 0, minute = 0): Date => {
  const wallClock = Date.UTC(year, month - 1, day, hour, minute);
  const firstGuess = wallClock - zoneOffsetMs(wallClock);
  const settled = wallClock - zoneOffsetMs(firstGuess);
  return new Date(settled);
};

const twoDigits = (value: number): string => String(value).padStart(2, "0");

export const zonedDateKey = (date: Date): string => {
  const parts = zonedDateParts(date);
  return `${String(parts.year).padStart(4, "0")}-${twoDigits(parts.month)}-${twoDigits(parts.day)}`;
};

export const zonedTimeValue = (date: Date): string => {
  const parts = zonedDateParts(date);
  return `${twoDigits(parts.hour)}:${twoDigits(parts.minute)}`;
};

export const zonedDayStart = (date: Date, dayOffset = 0): Date => {
  const parts = zonedDateParts(date);
  return zonedInstant(parts.year, parts.month, parts.day + dayOffset);
};

export const zonedWallClockInstant = (value: string): Date | null => {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}))?$/.exec(value.trim());
  if (!match) {
    return null;
  }
  const [, year, month, day, hour = "0", minute = "0"] = match;
  const instant = zonedInstant(Number(year), Number(month), Number(day), Number(hour), Number(minute));
  return Number.isFinite(instant.getTime()) ? instant : null;
};

const hourCycleOption = (): Pick<Intl.DateTimeFormatOptions, "hourCycle"> =>
  currentDisplay.hourCycle ? { hourCycle: currentDisplay.hourCycle } : {};

export const formatDisplayTime = (date: Date): string =>
  date.toLocaleTimeString(undefined, {
    hour: "numeric",
    minute: "2-digit",
    ...hourCycleOption(),
    timeZone: displayTimeZone(),
  });

export const formatDisplayDate = (date: Date, options: Intl.DateTimeFormatOptions): string =>
  date.toLocaleDateString(undefined, { ...options, timeZone: displayTimeZone() });

export const formatDateTimeInDisplay = (
  display: DateTimeDisplay,
  date: Date,
  options: Intl.DateTimeFormatOptions,
): string =>
  date.toLocaleString(undefined, {
    ...options,
    ...(display.hourCycle ? { hourCycle: display.hourCycle } : {}),
    timeZone: display.timeZone ?? deviceTimeZone(),
  });

export const formatDaySpan = (at: string | null, endsAt: string | null, time: (iso: string) => string): string | null =>
  at && endsAt ? `${time(at)} to ${time(endsAt)}` : at ? time(at) : endsAt ? `Until ${time(endsAt)}` : null;

export const formatDisplayDateTime = (date: Date, options: Intl.DateTimeFormatOptions): string =>
  formatDateTimeInDisplay(currentDisplay, date, options);
