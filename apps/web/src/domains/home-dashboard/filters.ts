import { DEFAULT_DAILY_BRIEF_TYPE_FILTERS } from "./constants";
import { buildDailyBriefProjection } from "./dailyBrief";
import type { HomeDashboardDailyData, HomeDailyBriefProjection, HomeDailyBriefTypeFilters } from "./types";

export const createDefaultDailyBriefTypeFilters = (): HomeDailyBriefTypeFilters => ({
  ...DEFAULT_DAILY_BRIEF_TYPE_FILTERS
});

export const applyDailyBriefTypeFilters = (
  projection: HomeDailyBriefProjection,
  filters: HomeDailyBriefTypeFilters,
  now: Date
): HomeDailyBriefProjection =>
  buildDailyBriefProjection(filterDailyBriefData(projection.data, filters), now);

const filterDailyBriefData = (
  data: HomeDashboardDailyData,
  filters: HomeDailyBriefTypeFilters
): HomeDashboardDailyData => ({
  dayEvents: filters.calendar ? data.dayEvents : [],
  timedTasks: filters.tasks ? data.timedTasks : [],
  untimedTasks: filters.tasks ? data.untimedTasks : [],
  overdueTasks: filters.tasks ? data.overdueTasks : [],
  timedReminders: filters.reminders ? data.timedReminders : [],
  overdueReminders: filters.reminders ? data.overdueReminders : []
});
