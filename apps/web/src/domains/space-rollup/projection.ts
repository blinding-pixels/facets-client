import { formatDisplayDateTime } from "../date-time";
import { calendarAllDayLabel, type CalendarEventDraft } from "../calendar";
import { isReminderPending, type ReminderRecord } from "../reminder";
import { isTaskOpen, taskDueSortInstant, type TaskRecord } from "../task";
import type { BuildSpaceRollupInput, SpaceRollupHighlight, SpaceRollupProjection } from "./types";

export const buildSpaceRollupProjection = ({
  now,
  projects,
  tasks,
  events,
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
  const upcomingEvents = events.filter((event) => new Date(event.start).getTime() >= now.getTime());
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
    summary:
      projects.length === 0
        ? "No Projects in this Space yet."
        : `${openTasks.length} open task${openTasks.length === 1 ? "" : "s"} across ${projects.length} Project${
            projects.length === 1 ? "" : "s"
          }.`,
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

export const spaceRollupChangeInstants = (events: CalendarEventDraft[]): number[] =>
  events.map((event) => new Date(event.start).getTime()).filter(Number.isFinite);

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

const eventHighlights = (events: CalendarEventDraft[]): SortableHighlight[] =>
  events.map((event) => ({
    id: event.id,
    kind: "event",
    title: event.title || "Untitled event",
    projectName: event.projectName ?? "Space calendar",
    detail: `${
      event.allDay
        ? `${formatDate(event.allDay.startDate)} • ${calendarAllDayLabel(event.allDay)}`
        : formatDateTime(event.start)
    }${event.location ? ` • ${event.location}` : ""}`,
    sortAt: new Date(event.start).getTime()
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
