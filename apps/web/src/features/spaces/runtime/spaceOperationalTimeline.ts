import type { SharedOperationalSurfaceProjectedSource } from "../../shared-surfaces";
import { relativeDateTimeLabel } from "../../../domains/home-read-model";
import { calendarEventWhenLabel } from "../../../domains/calendar";
import { isReminderPending } from "../../../domains/reminder";
import { isTaskOpen, taskDueDateTimeLabel, taskDueSortInstant } from "../../../domains/task";
import type { SpaceTimelineItemViewModel } from "../types";

type TimelineSeed = Omit<SpaceTimelineItemViewModel, "timestampText"> & {
  readonly timestampText: string | null;
};

export const UNDATED_TIMELINE_LABEL = "No date";

export const buildSpaceOperationalTimelineItems = (
  source: SharedOperationalSurfaceProjectedSource,
  referenceDate: Date
): SpaceTimelineItemViewModel[] => {
  const items: TimelineSeed[] = [
    ...source.tasks.filter((task) => isTaskOpen(task.status)).map((task) => ({
      id: `timeline-task:${task.id}`,
      itemType: "task" as const,
      label: task.title,
      timestamp: (task.due ? taskDueSortInstant(task.due)?.toISOString() : undefined) ?? "",
      timestampText: task.due ? taskDueDateTimeLabel(task.due, referenceDate) : null,
      itemId: task.id,
      reminderId: null,
      sourceProjectId: task.projectId ?? null
    })),
    ...source.events.map((event) => ({
      id: `timeline-event:${event.id}`,
      itemType: "event" as const,
      label: event.title,
      timestamp: event.start,
      timestampText: calendarEventWhenLabel(event, referenceDate),
      itemId: event.id,
      reminderId: null,
      sourceProjectId: event.projectId ?? null
    })),
    ...source.reminders.filter((reminder) => isReminderPending(reminder.status)).map((reminder) => ({
      id: `timeline-reminder:${reminder.id}`,
      itemType: "reminder" as const,
      label: reminder.title,
      timestamp: reminder.remindAt ?? "",
      timestampText: relativeDateTimeLabel(reminder.remindAt, referenceDate),
      itemId: null,
      reminderId: reminder.id,
      sourceProjectId: reminder.projectId ?? null
    }))
  ];

  return items
    .sort((left, right) => compareTimestampsDescending(left.timestamp, right.timestamp, left.id, right.id))
    .map((item) => ({
      ...item,
      timestampText: item.timestampText ?? UNDATED_TIMELINE_LABEL
    }));
};

const compareTimestampsDescending = (
  left: string,
  right: string,
  leftId: string,
  rightId: string
): number => {
  const leftTime = Date.parse(left);
  const rightTime = Date.parse(right);
  const leftKey = Number.isFinite(leftTime) ? leftTime : Number.NEGATIVE_INFINITY;
  const rightKey = Number.isFinite(rightTime) ? rightTime : Number.NEGATIVE_INFINITY;
  if (leftKey !== rightKey) {
    return rightKey - leftKey;
  }
  return right.localeCompare(left) || rightId.localeCompare(leftId);
};
