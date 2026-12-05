import type { StreamRecord } from "../stream";
import { relativeDateLabel, relativeDateTimeLabel } from "../home-read-model";
import type { HomeStreamRecordsOptions } from "./types";
import { notificationCopy } from "./notification-copy";
import { isTaskOpen, taskDueSortInstant } from "../task";
import { calendarEventWhenLabel } from "../calendar";

export const buildHomeStreamRecords = ({
  operationalSource,
  notifications,
  referenceDate
}: HomeStreamRecordsOptions): StreamRecord[] => [
  ...operationalSource.tasks.map((task) => ({
    id: `task:${task.id}`,
    title: task.title,
    kind: "task" as const,
    sourceLabel: task.projectName ?? task.spaceName ?? null,
    whenText: task.dueText ?? null,
    dueSortKey: task.due ? (taskDueSortInstant(task.due)?.toISOString() ?? null) : null,
    updatedSortKey: task.updatedAt ?? "",
    spaceId: task.spaceId,
    spaceName: task.spaceName,
    projectId: task.projectId,
    projectName: task.projectName,
    seen: true,
    done: !isTaskOpen(task.status),
    relevance: task.relevance
  })),
  ...operationalSource.events.map((event) => ({
    id: `event:${event.id}`,
    title: event.title,
    kind: "event" as const,
    sourceLabel: event.projectName ?? event.spaceName ?? null,
    whenText: calendarEventWhenLabel(event, referenceDate) ?? relativeDateLabel(event.start, referenceDate),
    dueSortKey: event.start,
    updatedSortKey: event.updatedAt ?? event.start,
    spaceId: event.spaceId,
    spaceName: event.spaceName,
    projectId: event.projectId,
    projectName: event.projectName,
    seen: true,
    relevance: event.relevance
  })),
  ...operationalSource.reminders.map((reminder) => ({
    id: `reminder:${reminder.id}`,
    title: reminder.title,
    kind: "reminder" as const,
    sourceLabel: reminder.projectName ?? reminder.spaceName ?? null,
    whenText: reminder.reminderTimeText,
    dueSortKey: reminder.remindAt ?? null,
    updatedSortKey: reminder.updatedAt ?? "",
    spaceId: reminder.spaceId,
    spaceName: reminder.spaceName,
    projectId: reminder.projectId,
    projectName: reminder.projectName,
    seen: true,
    done: reminder.status === "completed" || reminder.status === "dismissed",
    relevance: reminder.relevance
  })),
  ...notifications.map((notification) => {
    const { title, summary } = notificationCopy(notification);
    return {
      id: `notification:${notification.notificationId}`,
      title,
      body: summary,
      kind: "notification" as const,
      whenText: relativeDateTimeLabel(notification.createdAt, referenceDate) ?? notification.createdAt,
      dueSortKey: null,
      updatedSortKey: notification.createdAt,
      spaceId: notification.spaceId,
      seen: Boolean(notification.readAt),
      relevance: "relevant" as const
    };
  })
];
