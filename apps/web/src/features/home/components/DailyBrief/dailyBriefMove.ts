import type { DragEvent } from "react";
import type { HomeDailyBriefBacklogItem, HomeDailyBriefTimelineItem } from "../../../../domains/home-dashboard";
import type { HomeDailyBriefDay } from "../../types";

export const MINUTE_MS = 60_000;

export type DailyBriefMovable = (HomeDailyBriefTimelineItem | HomeDailyBriefBacklogItem) & {
  type: "tasks" | "reminders";
  spaceId: string;
};

export interface DailyBriefMove {
  item: DailyBriefMovable;
  atMs: number;
}

export const isMovable = (item: HomeDailyBriefTimelineItem | HomeDailyBriefBacklogItem): item is DailyBriefMovable =>
  item.type !== "calendar" && item.spaceId !== null;

export const onDay = (day: HomeDailyBriefDay, ms: number, stepMinutes = 5): number => {
  const start = Date.parse(day.startsAt);
  const step = stepMinutes * MINUTE_MS;
  return Math.min(Math.max(start + Math.round((ms - start) / step) * step, start), Date.parse(day.endsAt) - 5 * MINUTE_MS);
};

export const dayShare = (day: HomeDailyBriefDay, ms: number): number => {
  const start = Date.parse(day.startsAt);
  return Math.min(Math.max((ms - start) / (Date.parse(day.endsAt) - start), 0), 1);
};

export const briefItemDomId = (id: string): string => `daily-brief-item-${id}`;

export const atShare = (day: HomeDailyBriefDay, share: number): number => {
  const start = Date.parse(day.startsAt);
  return onDay(day, start + share * (Date.parse(day.endsAt) - start));
};

export interface DailyBriefDrag {
  onDragStart: (event: DragEvent, item: DailyBriefMovable) => void;
  onDragEnd: () => void;
}

export const DAILY_BRIEF_DRAG_TYPE = "application/x-facets-brief-item";

export const DAILY_BRIEF_MOVE_HELP_ID = "daily-brief-move-help";
