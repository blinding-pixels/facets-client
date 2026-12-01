import { formatDisplayDate, formatDisplayTime, zonedDateKey, zonedDayStart, zonedInstant, zonedTimeValue } from "../date-time";

export const parseIso = (value: string | null | undefined): Date | null => {
  if (!value) {
    return null;
  }
  const parsed = new Date(value);
  return Number.isFinite(parsed.getTime()) ? parsed : null;
};

export const localDateInputValue = (date: Date): string => zonedDateKey(date);

export const localTimeInputValue = (date: Date): string => zonedTimeValue(date);

export const localDateStart = (date: string, dayOffset = 0): Date | null => {
  const [year, month, day] = date.split("-").map(Number);
  const start = zonedInstant(year, month, day + dayOffset);
  return Number.isFinite(start.getTime()) ? start : null;
};

export const startOfLocalDay = (date: Date): Date => zonedDayStart(date);

export const relativeDateLabel = (value: string | null | undefined, referenceDate: Date): string | null => {
  const parsed = parseIso(value);
  return parsed ? relativeDayLabel(parsed, referenceDate) : null;
};

export const relativeDayLabel = (day: Date, referenceDate: Date): string => {
  const dayDelta = Math.round(
    (startOfLocalDay(day).getTime() - startOfLocalDay(referenceDate).getTime()) / 86_400_000
  );
  if (dayDelta === -1) {
    return "Yesterday";
  }
  if (dayDelta === 0) {
    return "Today";
  }
  if (dayDelta === 1) {
    return "Tomorrow";
  }
  return formatDisplayDate(day, { month: "short", day: "numeric" });
};

export const relativeDateTimeLabel = (value: string | null | undefined, referenceDate: Date): string | null => {
  const parsed = parseIso(value);
  if (!parsed) {
    return null;
  }
  const dayLabel = relativeDateLabel(value, referenceDate);
  const timeLabel = formatDisplayTime(parsed);
  return dayLabel ? `${dayLabel} at ${timeLabel}` : timeLabel;
};
