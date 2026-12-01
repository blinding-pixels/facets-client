import type { StreamRecord } from "../stream";
import { relativeDateLabel } from "../home-read-model";
import type { HomeStreamRecordsOptions } from "./types";
import { projectUserNotificationRows } from "./user-notifications";
import { taskDueSortInstant } from "../task";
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
    sourceLabel: task.projectName ?? task.spaceName ?? "Home",
    createdAtText: "",
    updatedAtText: task.dueText ?? "No due date",
    dueAtText: task.dueText,
    dueSortKey: task.due ? (taskDueSortInstant(task.due)?.toISOString() ?? null) : null,
    updatedSortKey: task.updatedAt ?? "",
    spaceId: task.spaceId,
    spaceName: task.spaceName,
    projectId: task.projectId,
    projectName: task.projectName,
    seen: true,
    relevance: task.relevance
  })),
  ...operationalSource.events.map((event) => ({
    id: `event:${event.id}`,
    title: event.title,
    kind: "event" as const,
    sourceLabel: event.projectName ?? event.spaceName ?? "Home",
    createdAtText: calendarEventWhenLabel(event, referenceDate) ?? event.start,
    updatedAtText: calendarEventWhenLabel(event, referenceDate) ?? event.start,
    dueAtText: relativeDateLabel(event.start, referenceDate),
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
    kind: "activity" as const,
    sourceLabel: reminder.projectName ?? reminder.spaceName ?? "Home",
    createdAtText: reminder.reminderTimeText,
    updatedAtText: reminder.reminderTimeText,
    dueAtText: reminder.reminderTimeText,
    dueSortKey: reminder.remindAt ?? null,
    updatedSortKey: reminder.updatedAt ?? "",
    spaceId: reminder.spaceId,
    spaceName: reminder.spaceName,
    projectId: reminder.projectId,
    projectName: reminder.projectName,
    seen: true,
    relevance: reminder.relevance
  })),
  ...projectUserNotificationRows(notifications, referenceDate).map((notification) => ({
    id: `notification:${notification.id}`,
    title: notification.title,
    body: notification.summary,
    kind: "activity" as const,
    sourceLabel: "Notifications",
    createdAtText: notification.timestampText,
    updatedAtText: notification.timestampText,
    dueAtText: null,
    dueSortKey: null,
    updatedSortKey: notification.createdAt,
    spaceId: notification.spaceId,
    seen: notification.read,
    relevance: "relevant" as const
  }))
];
