import { formatDisplayDate, zonedDateParts, zonedInstant } from "../../../domains/date-time";
import type { HomeDailyBriefProjection } from "../../../domains/home-dashboard";
import type { HomeDailyBriefDay, HomeDailyBriefViewModel } from "../types";

const AFTERNOON_HOUR = 12;
const EVENING_HOUR = 17;

export const createDailyBriefViewModel = (
  projection: HomeDailyBriefProjection,
  referenceDate: Date,
  day: HomeDailyBriefDay | null
): HomeDailyBriefViewModel => ({
  projection,
  referenceDate,
  day,
  greeting: greetingFor(referenceDate),
  dateLabel: formatDisplayDate(referenceDate, {
    weekday: "long",
    month: "long",
    day: "numeric"
  })
});

export const dailyBriefGreetingChangeInstants = (now: Date): number[] =>
  [AFTERNOON_HOUR, EVENING_HOUR].map((hour) => {
    const today = zonedDateParts(now);
    return zonedInstant(today.year, today.month, today.day, hour).getTime();
  });

const greetingFor = (date: Date): string => {
  const hour = zonedDateParts(date).hour;
  if (hour < AFTERNOON_HOUR) {
    return "Good morning";
  }
  if (hour < EVENING_HOUR) {
    return "Good afternoon";
  }
  return "Good evening";
};
