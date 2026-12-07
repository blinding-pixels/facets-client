import type {
  BackgroundStatusDto,
  SpaceOperationalEventDto,
  SpaceOperationalReminderDto,
  SpaceOperationalTaskDto
} from "@facets/contracts";
import { calendarEventWindow, type CalendarEventDraft } from "../../domains/calendar";
import { relativeDateTimeLabel } from "../../domains/home-read-model";
import { recurrenceLabel, type ReminderRecord, type ReminderStatus } from "../../domains/reminder";
import { taskDueDayLabel, type TaskPriority, type TaskRecord, type TaskStatus } from "../../domains/task";
import type { SpaceOperationalRecords } from "./runtime/useSpaceOperationalSurfaces";

export interface SharedOperationalSurfaceProjectionLabels {
  readonly spaceName?: string | null;
  readonly projectNames?: Readonly<Record<string, string>>;
}

export interface SharedOperationalSurfaceProjectedSource {
  readonly events: CalendarEventDraft[];
  readonly tasks: TaskRecord[];
  readonly reminders: ReminderRecord[];
}

export type SharedOperationalSurfaceProjectionScope =
  | { readonly kind: "space" }
  | { readonly kind: "project"; readonly sourceProjectId: string | null };

export const projectSharedOperationalSurfaceSpace = (
  space: SpaceOperationalRecords,
  options: {
    readonly scope: SharedOperationalSurfaceProjectionScope;
    readonly referenceDate: Date;
    readonly localReminderStates?: BackgroundStatusDto["reminderStates"] | null;
    readonly labels?: SharedOperationalSurfaceProjectionLabels;
  }
): SharedOperationalSurfaceProjectedSource => {
  const { spaceId, records } = space;
  const includesProject = (sourceProjectId: string | null): boolean =>
    options.scope.kind === "space" || options.scope.sourceProjectId === sourceProjectId;
  return {
    events: records.events
      .filter((event) => includesProject(event.sourceProjectId))
      .map((event) => projectEvent(spaceId, event, options.labels)),
    tasks: records.tasks
      .filter((task) => includesProject(task.sourceProjectId))
      .map((task) => projectTask(spaceId, task, options.referenceDate, options.labels)),
    reminders: records.reminders
      .filter((reminder) => includesProject(reminder.sourceProjectId))
      .map((reminder) =>
        projectReminder(spaceId, reminder, options.referenceDate, options.labels, options.localReminderStates === null)
      )
  };
};

export const projectSharedOperationalSurfaceHome = (
  spaces: readonly SpaceOperationalRecords[],
  options: {
    readonly referenceDate: Date;
    readonly localReminderStates?: BackgroundStatusDto["reminderStates"] | null;
    readonly labelsBySpaceId?: Readonly<Record<string, SharedOperationalSurfaceProjectionLabels>>;
  }
): SharedOperationalSurfaceProjectedSource => {
  const sources = [...spaces]
    .sort((left, right) => (left.spaceId < right.spaceId ? -1 : left.spaceId > right.spaceId ? 1 : 0))
    .map((space) =>
      projectSharedOperationalSurfaceSpace(space, {
        scope: { kind: "space" },
        referenceDate: options.referenceDate,
        labels: options.labelsBySpaceId?.[space.spaceId],
        localReminderStates: options.localReminderStates,
      })
    );
  return {
    events: sources.flatMap((source) => source.events),
    tasks: sources.flatMap((source) => source.tasks),
    reminders: sources.flatMap((source) => source.reminders)
  };
};

const projectTask = (
  spaceId: string,
  task: SpaceOperationalTaskDto,
  referenceDate: Date,
  labels?: SharedOperationalSurfaceProjectionLabels
): TaskRecord => ({
  id: task.id,
  title: task.title,
  status: parseTaskStatus(task.status.status),
  due: task.due,
  recurrenceText: recurrenceLabel(task.recurrence),
  dueText: task.due ? taskDueDayLabel(task.due, referenceDate) : null,
  priority: parseTaskPriority(task.priority),
  updatedAt: task.updatedAt,
  spaceId,
  spaceName: labels?.spaceName ?? null,
  projectId: task.sourceProjectId,
  projectName: resolveProjectName(task.sourceProjectId, labels),
  assignees: task.assignees,
  relevance: task.forMe ? "relevant" : "all"
});

const projectEvent = (
  spaceId: string,
  event: SpaceOperationalEventDto,
  labels?: SharedOperationalSurfaceProjectionLabels
): CalendarEventDraft => {
  const eventWindow = calendarEventWindow(event.schedule);
  return {
    id: event.id,
    title: event.title,
    start: eventWindow?.start ?? "",
    end: eventWindow?.end ?? "",
    allDay: eventWindow?.allDay ?? null,
    timezone: eventWindow?.timezone ?? "UTC",
    location: event.location,
    recurrenceText: recurrenceLabel(event.recurrence),
    updatedAt: event.updatedAt,
    spaceId,
    spaceName: labels?.spaceName ?? null,
    projectId: event.sourceProjectId,
    projectName: resolveProjectName(event.sourceProjectId, labels),
    assignees: event.assignees,
    relevance: event.forMe ? "relevant" : "all"
  };
};

const projectReminder = (
  spaceId: string,
  reminder: SpaceOperationalReminderDto,
  referenceDate: Date,
  labels?: SharedOperationalSurfaceProjectionLabels,
  unavailable = false
): ReminderRecord => {
  const remindAt = unavailable ? undefined : reminder.schedule.snoozedUntil ?? reminder.schedule.remindAt;
  return ({
  id: reminder.id,
  title: reminder.title,
  status: reminder.lifecycle.dismissedAt ? "dismissed" : unavailable ? "unavailable" : reminderStatus(reminder),
  remindAt,
  reminderTimeText:
    remindAt ? relativeDateTimeLabel(remindAt, referenceDate) ?? remindAt : "Reminder status unavailable",
  recurrenceText: recurrenceLabel(reminder.schedule.recurrence),
  location: reminder.location,
  updatedAt: reminder.updatedAt,
  spaceId,
  spaceName: labels?.spaceName ?? null,
  projectId: reminder.sourceProjectId,
  projectName: resolveProjectName(reminder.sourceProjectId, labels),
  assignees: reminder.assignees,
  relevance: reminder.forMe ? "relevant" : "all"
});
};

const reminderStatus = (reminder: SpaceOperationalReminderDto): ReminderStatus => {
  if (reminder.lifecycle.dismissedAt) {
    return "dismissed";
  }
  return reminder.lifecycle.firedAt ? "completed" : "scheduled";
};

const resolveProjectName = (
  sourceProjectId: string | null,
  labels?: SharedOperationalSurfaceProjectionLabels
): string | null => (sourceProjectId ? labels?.projectNames?.[sourceProjectId] ?? null : null);

const parseTaskStatus = (status: string): TaskStatus => (status === "done" ? "done" : "todo");

const parseTaskPriority = (priority: string | null): TaskPriority => {
  if (priority === "urgent" || priority === "high" || priority === "medium" || priority === "low") {
    return priority;
  }
  return null;
};
