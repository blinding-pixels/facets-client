import { DAILY_BRIEF_ACTIVE_WINDOW_MS } from "./constants";
import type {
  HomeDashboardDailyData,
  HomeDailyBriefBacklogItem,
  HomeDailyBriefCounts,
  HomeDailyBriefProjection,
  HomeDailyBriefState,
  HomeDailyBriefTimelineItem
} from "./types";
import { compareByIsoThenId, parseIso } from "../home-read-model";

export const buildDailyBriefProjection = (
  data: HomeDashboardDailyData,
  now: Date
): HomeDailyBriefProjection => {
  const timelineItems = buildTimelineItems(data);
  const backlogItems = buildBacklogItems(data);

  return {
    data,
    state: resolveDailyBriefState(data, now),
    counts: countDailyBriefItems(data),
    timelineItems,
    backlogItems
  };
};

export const countDailyBriefItems = (data: HomeDashboardDailyData): HomeDailyBriefCounts => ({
  events: data.dayEvents.length,
  tasks: data.timedTasks.length + data.untimedTasks.length,
  reminders: data.timedReminders.length,
  backlog: data.overdueTasks.length + data.untimedTasks.length + data.overdueReminders.length
});

export const resolveDailyBriefState = (data: HomeDashboardDailyData, now: Date): HomeDailyBriefState => {
  const nowMs = now.getTime();
  const windowEndMs = nowMs + DAILY_BRIEF_ACTIVE_WINDOW_MS;
  const hasActiveDay =
    data.dayEvents.some((event) => hasActiveEventTime(event.startAtIso, event.endAtIso, nowMs, windowEndMs))
    || data.timedTasks.some((task) => hasActiveScheduledTime(task.dueAtIso, nowMs, windowEndMs))
    || data.timedReminders.some((reminder) => hasActiveScheduledTime(reminder.remindAtIso, nowMs, windowEndMs));

  if (hasActiveDay) {
    return "active-day";
  }

  return data.overdueTasks.length > 0 || data.untimedTasks.length > 0 || data.overdueReminders.length > 0
    ? "empty-backlog"
    : "true-zero";
};

const buildTimelineItems = (data: HomeDashboardDailyData): HomeDailyBriefTimelineItem[] =>
  [
    ...data.dayEvents.map((event) => ({
      id: event.id,
      recordId: event.recordId,
      type: "calendar" as const,
      title: event.title,
      timeIso: event.startAtIso,
      at: event.at,
      endsAt: event.endsAt,
      allDay: event.at === null && event.endsAt === null,
      spaceId: event.spaceId,
      spaceName: event.spaceName,
      sourceProjectId: event.sourceProjectId,
      occurrence: event.occurrence,
      details: event.details
    })),
    ...data.timedTasks.map((task) => ({
      id: task.id,
      recordId: task.recordId,
      type: "tasks" as const,
      title: task.title,
      timeIso: task.dueAtIso,
      at: task.dueAtIso,
      endsAt: null,
      spaceId: task.spaceId,
      spaceName: task.spaceName,
      sourceProjectId: task.sourceProjectId,
      occurrence: task.occurrence,
      details: task.details
    })),
    ...data.timedReminders.map((reminder) => ({
      id: reminder.id,
      recordId: reminder.recordId,
      type: "reminders" as const,
      title: reminder.title,
      timeIso: reminder.remindAtIso,
      at: reminder.remindAtIso,
      endsAt: null,
      spaceId: reminder.spaceId,
      spaceName: reminder.spaceName,
      sourceProjectId: reminder.sourceProjectId,
      occurrence: reminder.occurrence,
      details: reminder.details
    }))
  ].sort((left, right) => compareByIsoThenId(left.timeIso, right.timeIso, left.id, right.id));

const buildBacklogItems = (data: HomeDashboardDailyData): HomeDailyBriefBacklogItem[] =>
  [
    ...data.overdueTasks.map((task) => ({
      id: task.id,
      recordId: task.recordId,
      type: "tasks" as const,
      title: task.title,
      timeIso: task.dueAtIso,
      reason: "overdue" as const,
      spaceId: task.spaceId,
      spaceName: task.spaceName,
      sourceProjectId: task.sourceProjectId,
      occurrence: task.occurrence,
      details: task.details
    })),
    ...data.untimedTasks.map((task) => ({
      id: task.id,
      recordId: task.recordId,
      type: "tasks" as const,
      title: task.title,
      timeIso: task.dueAtIso,
      reason: "untimed-today" as const,
      spaceId: task.spaceId,
      spaceName: task.spaceName,
      sourceProjectId: task.sourceProjectId,
      occurrence: task.occurrence,
      details: task.details
    })),
    ...data.overdueReminders.map((reminder) => ({
      id: reminder.id,
      recordId: reminder.recordId,
      type: "reminders" as const,
      title: reminder.title,
      timeIso: reminder.remindAtIso,
      reason: "overdue" as const,
      spaceId: reminder.spaceId,
      spaceName: reminder.spaceName,
      sourceProjectId: reminder.sourceProjectId,
      occurrence: reminder.occurrence,
      details: reminder.details,
      reminder: { recordId: reminder.recordId, spaceId: reminder.spaceId, occurrence: reminder.occurrence ?? null }
    }))
  ].sort((left, right) => compareByIsoThenId(left.timeIso, right.timeIso, left.id, right.id));

const hasActiveScheduledTime = (value: string, nowMs: number, windowEndMs: number): boolean => {
  const parsed = parseIso(value);
  if (!parsed) {
    return false;
  }
  const scheduledMs = parsed.getTime();
  return scheduledMs >= nowMs && scheduledMs <= windowEndMs;
};

const hasActiveEventTime = (startValue: string, endValue: string, nowMs: number, windowEndMs: number): boolean => {
  const start = parseIso(startValue);
  const end = parseIso(endValue);
  return Boolean(start && end && end.getTime() >= nowMs && start.getTime() <= windowEndMs);
};
