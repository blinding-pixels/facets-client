export const DAILY_BRIEF_ACTIVE_WINDOW_HOURS = 12;

export const DAILY_BRIEF_ACTIVE_WINDOW_MS = DAILY_BRIEF_ACTIVE_WINDOW_HOURS * 60 * 60 * 1000;

export const DEFAULT_DAILY_BRIEF_TYPE_FILTERS = {
  calendar: true,
  tasks: true,
  reminders: true
} as const;
