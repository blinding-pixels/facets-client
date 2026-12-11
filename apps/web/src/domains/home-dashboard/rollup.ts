import type { SpaceOperationalDaysDto } from "@facets/contracts";
import { DAILY_BRIEF_ACTIVE_WINDOW_MS } from "./constants";
import { buildDailyBriefProjection } from "./dailyBrief";
import { compareByIsoThenId, parseIso } from "../home-read-model";
import type { HomeDailyBriefProjection, HomeDashboardDailyData } from "./types";

export const buildHomeDailyBrief = (
  today: SpaceOperationalDaysDto | null,
  now: Date,
  spaceNames: ReadonlyMap<string, string> = new Map()
): HomeDailyBriefProjection => {
  const data: HomeDashboardDailyData = {
    dayEvents: [],
    timedTasks: [],
    untimedTasks: [],
    overdueTasks: [],
    timedReminders: [],
    overdueReminders: []
  };

  for (const day of [...(today?.overdue ?? []), ...(today?.days ?? [])]) {
    for (const item of day.items) {
      const summary = {
        id: item.id,
        recordId: item.recordId,
        title: item.title,
        spaceId: item.spaceId,
        spaceName: spaceNames.get(item.spaceId) ?? null,
        sourceProjectId: item.sourceProjectId,
        occurrence: item.occurrence,
        details: item
      };
      const at = item.at ?? day.startsAt;
      if (item.kind === "event") {
        data.dayEvents.push({ ...summary, startAtIso: at, endAtIso: item.endsAt ?? day.endsAt, at: item.at, endsAt: item.endsAt });
      } else if (item.kind === "task") {
        const task = { ...summary, dueAtIso: at };
        if (item.backlog) {
          (item.overdue ? data.overdueTasks : data.untimedTasks).push(task);
        } else if (item.open) {
          data.timedTasks.push(task);
        }
      } else if (item.backlog) {
        data.overdueReminders.push({ ...summary, remindAtIso: at });
      } else if (item.open && item.upcoming) {
        data.timedReminders.push({ ...summary, remindAtIso: at });
      }
    }
  }

  sortDailyData(data);
  return buildDailyBriefProjection(data, now);
};

export const homeDailyBriefChangeInstants = (today: SpaceOperationalDaysDto | null): number[] =>
  (today?.days ?? []).flatMap((day) =>
    day.items.flatMap((item) => [...scheduledEdges(item.at), ...instantOf(item.endsAt)])
  );

const scheduledEdges = (value: string | null): number[] =>
  instantOf(value).flatMap((at) => [at - DAILY_BRIEF_ACTIVE_WINDOW_MS, at]);

const instantOf = (value: string | null): number[] => {
  const parsed = parseIso(value);
  return parsed ? [parsed.getTime()] : [];
};

const sortDailyData = (data: HomeDashboardDailyData): void => {
  data.dayEvents.sort((left, right) => compareByIsoThenId(left.startAtIso, right.startAtIso, left.id, right.id));
  for (const tasks of [data.timedTasks, data.untimedTasks, data.overdueTasks]) {
    tasks.sort((left, right) => compareByIsoThenId(left.dueAtIso, right.dueAtIso, left.id, right.id));
  }
  for (const reminders of [data.timedReminders, data.overdueReminders]) {
    reminders.sort((left, right) => compareByIsoThenId(left.remindAtIso, right.remindAtIso, left.id, right.id));
  }
};
