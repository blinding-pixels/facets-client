import { useEffect, useMemo } from "react";
import type { AccountClockDto, AccountSettingsDto, AccountWeekdayDto } from "@facets/contracts";
import {
  DEFAULT_DATE_TIME_DISPLAY,
  publishDateTimeDisplay,
  zonedDayStart,
  type DateTimeDisplay,
} from "../../../domains/date-time";
import { requestWallClockRecheck } from "../../../platform/runtime";
import { useAccountSettings } from "./useAccountSettings";

const WEEKDAY_NUMBER: Record<AccountWeekdayDto, number> = {
  sunday: 0,
  monday: 1,
  tuesday: 2,
  wednesday: 3,
  thursday: 4,
  friday: 5,
  saturday: 6,
};

const HOUR_CYCLE: Record<AccountClockDto, DateTimeDisplay["hourCycle"]> = {
  automatic: null,
  "twelve-hour": "h12",
  "twenty-four-hour": "h23",
};

export const dateTimeDisplayFromSettings = (snapshot: AccountSettingsDto): DateTimeDisplay => {
  return snapshot.settings.reduce<DateTimeDisplay>((next, { setting, value }) => {
    if (setting === "time-zone" && value.kind === "timeZone") {
      return { ...next, timeZone: value.value };
    }
    if (setting === "clock" && value.kind === "clock") {
      return { ...next, hourCycle: HOUR_CYCLE[value.value] };
    }
    if (setting === "week-start" && value.kind === "weekday") {
      return { ...next, weekStartsOn: WEEKDAY_NUMBER[value.value] };
    }
    if (setting === "weekend-days" && value.kind === "weekdays") {
      return { ...next, weekendDays: value.value.map((day) => WEEKDAY_NUMBER[day]).sort() };
    }
    return next;
  }, DEFAULT_DATE_TIME_DISPLAY);
};

const publish = (display: DateTimeDisplay) => {
  if (publishDateTimeDisplay(display)) {
    requestWallClockRecheck();
  }
};

export const AccountDateTimeDisplaySync = () => {
  const { data } = useAccountSettings();
  const display = useMemo(
    () => (data?.status === "available" ? dateTimeDisplayFromSettings(data) : null),
    [data]
  );
  const pinnedTimeZone = display?.timeZone ?? null;

  useEffect(() => {
    if (display) {
      publish(display);
    }
  }, [display]);

  useEffect(() => {
    if (!pinnedTimeZone) {
      return;
    }
    let timer: number | undefined;
    const armForNextDay = () => {
      const wait = zonedDayStart(new Date(), 1).getTime() - Date.now();
      timer = window.setTimeout(() => {
        requestWallClockRecheck();
        armForNextDay();
      }, Math.max(wait + 1, 1));
    };
    armForNextDay();
    return () => window.clearTimeout(timer);
  }, [pinnedTimeZone]);

  useEffect(() => () => publish(DEFAULT_DATE_TIME_DISPLAY), []);

  return null;
};
