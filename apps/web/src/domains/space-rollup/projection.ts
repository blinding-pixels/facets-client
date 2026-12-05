import type { SpaceOperationalDayItemDto, SpaceOperationalDaysDto } from "@facets/contracts";
import { formatDisplayDateTime } from "../date-time";
import { calendarAllDayLabel, type CalendarEventDraft } from "../calendar";
import { isReminderPending, type ReminderRecord } from "../reminder";
import { isTaskOpen, taskDueSortInstant, type TaskRecord } from "../task";
import type { BuildSpaceRollupInput, SpaceRollupHighlight, SpaceRollupProjection } from "./types";

export const buildSpaceRollupProjection = ({
  projects,
  tasks,
  events,
  records,
  reminders,
  unreadReason
}: BuildSpaceRollupInput): SpaceRollupProjection => {
  const projectsMetric = {
    id: "projects",
    label: "Projects",
    value: projects.length
  };
  if (unreadReason) {
    return {
      summary: unreadReason,
      metrics: [projectsMetric],
      highlights: [],
      unreadReason
    };
  }

  const openTasks = tasks.filter((task) => isTaskOpen(task.status));
  const drafts = new Map(events.map((event) => [event.id, event]));
  const upcomingEvents = (records?.days ?? []).flatMap((day) =>
    day.items.filter((item) => item.kind === "event" && item.upcoming).map((item) => ({ item, day, event: drafts.get(item.recordId) }))
  );
  const pendingReminders = reminders.filter((reminder) => isReminderPending(reminder.status));
  const highlights = [
    ...taskHighlights(openTasks),
    ...eventHighlights(upcomingEvents),
    ...reminderHighlights(pendingReminders)
  ]
    .sort((left, right) => left.sortAt - right.sortAt)
    .slice(0, 4)
    .map((highlight) => ({
      id: highlight.id,
      kind: highlight.kind,
      title: highlight.title,
      projectName: highlight.projectName,
      detail: highlight.detail
    }));

  return {
    summary: openTaskSummary(openTasks),
    metrics: [
      projectsMetric,
      {
        id: "tasks",
        label: "Open tasks",
        value: openTasks.length
      },
      {
        id: "events",
        label: "Upcoming events",
        value: upcomingEvents.length
      },
      {
        id: "reminders",
        label: "Pending reminders",
        value: pendingReminders.length
      }
    ],
    highlights,
    unreadReason: null
  };
};

const count = (amount: number, noun: string): string => `${amount} ${noun}${amount === 1 ? "" : "s"}`;

const openTaskSummary = (openTasks: TaskRecord[]): string => {
  const inProjects = openTasks.filter((task) => task.projectId);
  const inSpace = openTasks.length - inProjects.length;
  const projects = `in ${count(new Set(inProjects.map((task) => task.projectId)).size, "Project")}`;
  if (openTasks.length === 0) return "No open tasks.";
  if (inProjects.length === 0) return `${count(inSpace, "open task")} in this Space.`;
  if (inSpace === 0) return `${count(inProjects.length, "open task")} ${projects}.`;
  return `${count(openTasks.length, "open task")}: ${inSpace} in this Space, ${inProjects.length} ${projects}.`;
};

interface SortableHighlight extends SpaceRollupHighlight {
  sortAt: number;
}

const taskHighlights = (tasks: TaskRecord[]): SortableHighlight[] =>
  tasks.map((task) => ({
    id: task.id,
    kind: "task",
    title: task.title || "Untitled task",
    projectName: task.projectName ?? "Space-level work",
    detail: task.due
      ? `Due ${task.due.kind === "date" ? formatDate(task.due.date) : formatDateTime(task.due.at)}`
      : "No due date",
    sortAt: (task.due ? taskDueSortInstant(task.due)?.getTime() : undefined) ?? Number.MAX_SAFE_INTEGER
  }));

const eventHighlights = (
  events: { item: SpaceOperationalDayItemDto; day: SpaceOperationalDaysDto["days"][number]; event?: CalendarEventDraft }[]
): SortableHighlight[] =>
  events.map(({ item, day, event }) => ({
    id: item.id,
    kind: "event",
    title: item.title || "Untitled event",
    projectName: event?.projectName ?? "Space calendar",
    detail: `${
      item.at
        ? formatDateTime(item.at)
        : `${formatDate(day.date)} • ${event?.allDay && !item.repeats ? calendarAllDayLabel(event.allDay) : "All day"}`
    }${item.location ? ` • ${item.location}` : ""}`,
    sortAt: new Date(item.at ?? day.startsAt).getTime()
  }));

const reminderHighlights = (reminders: ReminderRecord[]): SortableHighlight[] =>
  reminders.map((reminder) => ({
    id: reminder.id,
    kind: "reminder",
    title: reminder.title,
    projectName: reminder.projectName ?? "Space reminder",
    detail: reminder.remindAt
      ? `Reminder ${formatDateTime(reminder.remindAt)}`
      : `Reminder ${reminder.reminderTimeText}`,
    sortAt: reminder.remindAt ? new Date(reminder.remindAt).getTime() : Number.MAX_SAFE_INTEGER
  }));

const formatDate = (value: string): string =>
  new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", timeZone: "UTC" }).format(
    new Date(`${value}T00:00:00Z`)
  );

const formatDateTime = (value: string): string =>
  formatDisplayDateTime(new Date(value), {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit"
  });
