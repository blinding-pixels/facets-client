import type { SpaceOperationalDayItemDto } from "@facets/contracts";
export type HomeDailyBriefState = "active-day" | "empty-backlog" | "true-zero";
export type HomeDailyBriefTypeFilterId = "calendar" | "tasks" | "reminders";

interface HomeDashboardItemSummary {
  id: string;
  recordId: string;
  title: string;
  spaceId: string;
  spaceName?: string | null;
  sourceProjectId: string | null;
  occurrence?: string | null;
  details?: SpaceOperationalDayItemDto;
}

export interface HomeDashboardTaskSummary extends HomeDashboardItemSummary {
  dueAtIso: string;
}

export interface HomeDashboardEventSummary extends HomeDashboardItemSummary {
  startAtIso: string;
  endAtIso: string;
  at: string | null;
  endsAt: string | null;
}

export interface HomeDashboardReminderSummary extends HomeDashboardItemSummary {
  remindAtIso: string;
}

export interface HomeDashboardDailyData {
  dayEvents: HomeDashboardEventSummary[];
  timedTasks: HomeDashboardTaskSummary[];
  untimedTasks: HomeDashboardTaskSummary[];
  overdueTasks: HomeDashboardTaskSummary[];
  timedReminders: HomeDashboardReminderSummary[];
  overdueReminders: HomeDashboardReminderSummary[];
}

export interface HomeDailyBriefCounts {
  events: number;
  tasks: number;
  reminders: number;
  backlog: number;
}

export interface HomeDailyBriefTimelineItem {
  id: string;
  recordId: string;
  type: HomeDailyBriefTypeFilterId;
  title: string;
  timeIso: string;
  at: string | null;
  endsAt: string | null;
  allDay?: boolean;
  spaceId: string | null;
  spaceName?: string | null;
  sourceProjectId: string | null;
  occurrence?: string | null;
  details?: SpaceOperationalDayItemDto;
}

export interface HomeDailyBriefBacklogItem {
  id: string;
  recordId: string;
  type: Exclude<HomeDailyBriefTypeFilterId, "calendar">;
  title: string;
  timeIso: string;
  reason: "overdue" | "untimed-today";
  spaceId: string | null;
  spaceName?: string | null;
  sourceProjectId: string | null;
  occurrence?: string | null;
  details?: SpaceOperationalDayItemDto;
  reminder?: { recordId: string; spaceId: string; occurrence: string | null };
}

export interface HomeDailyBriefProjection {
  data: HomeDashboardDailyData;
  state: HomeDailyBriefState;
  counts: HomeDailyBriefCounts;
  timelineItems: HomeDailyBriefTimelineItem[];
  backlogItems: HomeDailyBriefBacklogItem[];
}

export type HomeDailyBriefTypeFilters = Record<HomeDailyBriefTypeFilterId, boolean>;
