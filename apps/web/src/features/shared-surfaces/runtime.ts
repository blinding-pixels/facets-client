import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type {
  CaptureTaskDueDto,
  ReminderSnoozeDto,
  SpaceOperationalEventScheduleDto,
  SpaceOperationalMutationDto
} from "@facets/contracts";
import { projectCalendarWeek } from "../../domains/calendar";
import { projectReminders, type ReminderRecord } from "../../domains/reminder";
import { projectTasks, type TaskRecord } from "../../domains/task";
import type { CalendarViewModel } from "../calendar";
import { spaceOperationalMutationFailure } from "../../platform/failures";
import { useFailureReport } from "../../ui/error-slip";
import { usePlatform } from "../../platform/context";
import { useWallClock } from "../../platform/runtime";
import { deviceTimeZone, zonedWallClockInstant } from "../../domains/date-time";
import { operationalDayQueryKeys } from "./queryKeys";
import { isoToDateTimeLocalInput } from "./runtime/intentPreviewMapping";
import { useSpaceOperationalSurfacesRuntime } from "./runtime/SpaceOperationalSurfacesProvider";
import type {
  SharedReminderSource,
  SharedSurfaceReminderDraft,
  SharedReminderSurfaceState,
  SharedSurfaceContext,
  SharedSurfaceEventDraftInput,
  SharedSurfaceRuntime,
  SharedSurfaceTargetOption,
  SharedSurfaceTaskDraft,
  SharedSurfaceRecordRef,
  SharedSurfaceTimeMove,
  SharedTaskSource,
  SharedTaskSurfaceState
} from "./types";
import type { SpaceOperationalMutationOutcome } from "./runtime/useSpaceOperationalSurfaces";

const taskHeadingByContext = {
  home: "Home Tasks",
  space: "Space Tasks",
  project: "Project Tasks"
} as const;

const reminderHeadingByContext = {
  home: "Home Reminders",
  space: "Space Reminders",
  project: "Project Reminders"
} as const;

const calendarContextLabelByContext = {
  home: "Home",
  space: "Space",
  project: "Project"
} as const;

const RELEVANT_ONLY_SCOPE = "relevant" as const;


interface SharedSurfaceMutationState {
  isMutating: boolean;
  errorMessage: string | null;
}

interface SharedSurfaceMutationController extends SharedSurfaceMutationState {
  reset: () => void;
  run: (
    operation: () => Promise<SpaceOperationalMutationOutcome>
  ) => Promise<SpaceOperationalMutationOutcome>;
}

const UNRESOLVED_TARGET_MESSAGE = "This view is unavailable right now.";

const useSharedSurfaceMutation = (): SharedSurfaceMutationController => {
  const report = useFailureReport();
  const operationGeneration = useRef(0);
  const [state, setState] = useState<SharedSurfaceMutationState>({
    isMutating: false,
    errorMessage: null
  });
  const reset = useCallback(() => {
    operationGeneration.current += 1;
    setState({ isMutating: false, errorMessage: null });
  }, []);
  const run = useCallback(async (
    operation: () => Promise<SpaceOperationalMutationOutcome>
  ): Promise<SpaceOperationalMutationOutcome> => {
    const generation = ++operationGeneration.current;
    setState({ isMutating: true, errorMessage: null });
    try {
      const result = await operation();
      if (result.status !== "applied") {
        if (operationGeneration.current === generation) {
          setState({
            isMutating: false,
            errorMessage: report(spaceOperationalMutationFailure(result.unavailableReason))
          });
        }
        return result;
      }
      if (operationGeneration.current === generation) {
        setState({ isMutating: false, errorMessage: null });
      }
      return result;
    } catch {
      const unavailableReason = null;
      if (operationGeneration.current === generation) {
        setState({
          isMutating: false,
          errorMessage: report(spaceOperationalMutationFailure(null))
        });
      }
      return {
        status: "unavailable",
        unavailableReason
      };
    }
  }, [report]);
  return { ...state, reset, run };
};

export const useSharedSurfaceRuntime = (context: SharedSurfaceContext, calendarShown: boolean): SharedSurfaceRuntime => {
  const mutate = context.mutationConfig.mutate;
  const resetKey = `${context.kind}:${context.scopeId}`;
  const { sharedSurfacesAdapter, shellAdapter } = usePlatform();
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const revision = useSyncExternalStore(surfaces.subscribeAll, surfaces.allRevision, surfaces.allRevision);
  const [shown, setShown] = useState<{ weekOf: string | null; day: string | null }>({ weekOf: null, day: null });
  const taskMutation = useSharedSurfaceMutation();
  const reminderMutation = useSharedSurfaceMutation();
  const calendarMutation = useSharedSurfaceMutation();
  const taskRecords = useMemo(
    () => (context.taskSource.kind === "available" ? context.taskSource.records : []),
    [context.taskSource]
  );
  const reminderRecords = useMemo(
    () => (context.reminderSource.kind === "available" ? context.reminderSource.records : []),
    [context.reminderSource]
  );
  const calendarRecords = context.calendarSource.events;

  useEffect(() => {
    setShown({ weekOf: null, day: null });
    taskMutation.reset();
    reminderMutation.reset();
    calendarMutation.reset();
  }, [resetKey]);

  const targets = context.mutationConfig.targets;
  const defaultTargetId = useMemo(() => resolveDefaultTargetId(context, targets), [context, targets]);
  const capturePreview = useMemo(
    () => ({
      context,
      previewCapture: context.mutationConfig.previewCapture
    }),
    [context]
  );

  const spaceIds = useMemo(
    () => [...new Set(calendarRecords.flatMap((event) => (event.spaceId ? [event.spaceId] : [])))].sort(),
    [calendarRecords]
  );
  const [changesAt, setChangesAt] = useState("");
  const changeInstants = useMemo(() => () => (changesAt ? [Date.parse(changesAt)] : []), [changesAt]);
  const now = useWallClock(changeInstants).getTime();
  const week = useQuery({
    enabled: calendarShown && !surfaces.isLoading,
    placeholderData: keepPreviousData,
    queryKey: [...operationalDayQueryKeys.all, { spaceIds, revision, now, weekOf: shown.weekOf }],
    queryFn: () =>
      sharedSurfacesAdapter.loadDay({ spaceIds, deviceTimeZone: deviceTimeZone(), range: { kind: "week", of: shown.weekOf } })
  });
  const nextChangesAt = week.data?.changesAt ?? "";
  if (nextChangesAt !== changesAt) {
    setChangesAt(nextChangesAt);
  }
  const calendarProjection = useMemo(
    () => (week.data ? projectCalendarWeek(week.data, calendarRecords, shown.day) : null),
    [calendarRecords, shown.day, week.data]
  );
  const selectedEventId = context.selectedItem?.kind === "event" ? context.selectedItem.id : null;
  const selectedEventStatus = useMemo(
    () =>
      selectedEventId
        ? context.calendarSource.events.some((event) => event.id === selectedEventId)
          ? "Selected event restored from search."
          : "The requested event is missing or inaccessible. Select another event from the calendar."
        : null,
    [context.calendarSource.events, selectedEventId]
  );

  const runMutation = useCallback(
    async (
      mutation: ReturnType<typeof useSharedSurfaceMutation>,
      operation: () => Promise<SpaceOperationalMutationOutcome>
    ) => {
      return mutation.run(operation);
    },
    []
  );

  const createTask = useCallback(
    async (draft: SharedSurfaceTaskDraft): Promise<boolean> => {
      const target = resolveTarget(targets, draft.targetId, defaultTargetId);
      if (!target) {
        await taskMutation.run(() => Promise.reject(new Error(UNRESOLVED_TARGET_MESSAGE)));
        return false;
      }
      let due: CaptureTaskDueDto | null;
      try {
        due = taskDueFromForm(draft.dueDate, draft.dueTime);
      } catch (error) {
        await taskMutation.run(() => Promise.reject(error));
        return false;
      }
      const outcome = await runMutation(taskMutation, async () =>
        mutate(target.spaceId, {
          kind: "createTask",
          recurrenceJson: draft.recurrence ? JSON.stringify(draft.recurrence) : null,
          sourceProjectId: target.sourceProjectId,
          title: draft.title.trim(),
          priority: draft.priority,
          due
        })
      );
      return outcome.status === "applied";
    },
    [
      defaultTargetId,
      mutate,
      runMutation,
      targets,
      taskMutation.run
    ]
  );

  const completeTask = useCallback(
    async (ref: SharedSurfaceRecordRef) => {
      const task = taskRecords.find(isRecord(ref));
      const spaceId = task?.spaceId;
      if (!task || !spaceId) {
        await taskMutation.run(() => Promise.reject(new Error("This task is unavailable right now.")));
        return;
      }
      await runMutation(taskMutation, async () =>
        mutate(spaceId, {
          kind: "completeTask",
          itemId: task.id,
          sourceProjectId: task.projectId ?? null,
          occurrence: task.recurrenceText ? seenDue(task) : null
        })
      );
    },
    [mutate, runMutation, taskRecords]
  );

  const reopenTask = useCallback(
    async (ref: SharedSurfaceRecordRef) => {
      const task = taskRecords.find(isRecord(ref));
      const spaceId = task?.spaceId;
      if (!task || !spaceId) {
        await taskMutation.run(() => Promise.reject(new Error("This task is unavailable right now.")));
        return;
      }
      await runMutation(taskMutation, async () =>
        mutate(spaceId, {
          kind: "reopenTask",
          itemId: task.id,
          sourceProjectId: task.projectId ?? null
        })
      );
    },
    [mutate, runMutation, taskRecords]
  );

  const deleteTask = useCallback(
    async (ref: SharedSurfaceRecordRef, onlyThisOne = false) => {
      const task = taskRecords.find(isRecord(ref));
      const spaceId = task?.spaceId;
      if (!task || !spaceId) {
        await taskMutation.run(() => Promise.reject(new Error("This task is unavailable right now.")));
        return;
      }
      await runMutation(taskMutation, async () =>
        mutate(spaceId, {
          kind: "deleteTask",
          itemId: task.id,
          sourceProjectId: task.projectId ?? null,
          occurrence: onlyThisOne ? seenDue(task) : null
        })
      );
    },
    [mutate, runMutation, taskRecords]
  );

  const createReminder = useCallback(
    async (draft: SharedSurfaceReminderDraft): Promise<boolean> => {
      const target = resolveTarget(targets, draft.targetId, defaultTargetId);
      if (!target) {
        await reminderMutation.run(() => Promise.reject(new Error(UNRESOLVED_TARGET_MESSAGE)));
        return false;
      }
      let remindAtIso: string;
      try {
        remindAtIso = toIso(draft.remindAt);
      } catch (error) {
        await reminderMutation.run(() => Promise.reject(error));
        return false;
      }
      const outcome = await runMutation(reminderMutation, async () =>
        mutate(target.spaceId, {
          kind: "createReminder",
          sourceProjectId: target.sourceProjectId,
          title: draft.title.trim(),
          remindAt: remindAtIso,
          recurrenceJson: draft.recurrence ? JSON.stringify(draft.recurrence) : null,
          location: draft.location
        })
      );
      return outcome.status === "applied";
    },
    [
      defaultTargetId,
      mutate,
      reminderMutation.run,
      runMutation,
      targets
    ]
  );

  const changeReminder = useCallback(
    async (ref: SharedSurfaceRecordRef, change: (reminder: ReminderRecord) => SpaceOperationalMutationDto) => {
      const reminder = reminderRecords.find(isRecord(ref));
      const spaceId = reminder?.spaceId;
      if (!reminder || !spaceId) {
        await reminderMutation.run(() =>
          Promise.reject(new Error("This reminder is unavailable right now."))
        );
        return;
      }
      await runMutation(reminderMutation, async () => mutate(spaceId, change(reminder)));
    },
    [mutate, reminderRecords, runMutation]
  );

  const dismissReminder = useCallback(
    (ref: SharedSurfaceRecordRef, occurrence: string | null = null) =>
      changeReminder(ref, (reminder) => ({
        kind: "dismissReminder",
        reminderId: reminder.id,
        sourceProjectId: reminder.projectId ?? null,
        occurrence
      })),
    [changeReminder]
  );

  const snoozeReminder = useCallback(
    (ref: SharedSurfaceRecordRef, until: ReminderSnoozeDto) =>
      changeReminder(ref, (reminder) => ({
        kind: "snoozeReminder",
        reminderId: reminder.id,
        sourceProjectId: reminder.projectId ?? null,
        until,
        occurrence: reminder.remindAt ?? null
      })),
    [changeReminder]
  );

  const deleteReminder = useCallback(
    (ref: SharedSurfaceRecordRef, onlyThisOne = false) =>
      changeReminder(ref, (reminder) => ({
        kind: "deleteReminder",
        reminderId: reminder.id,
        sourceProjectId: reminder.projectId ?? null,
        occurrence: onlyThisOne ? reminder.remindAt ?? null : null
      })),
    [changeReminder]
  );

  const createEvent = useCallback(
    async (draft: SharedSurfaceEventDraftInput): Promise<boolean> => {
      const target = resolveTarget(targets, draft.targetId, defaultTargetId);
      if (!target) {
        await calendarMutation.run(() => Promise.reject(new Error(UNRESOLVED_TARGET_MESSAGE)));
        return false;
      }
      let schedule: SpaceOperationalEventScheduleDto;
      try {
        schedule = eventScheduleFromForm(draft);
      } catch (error) {
        await calendarMutation.run(() => Promise.reject(error));
        return false;
      }
      const outcome = await runMutation(calendarMutation, async () =>
        mutate(target.spaceId, {
          kind: "createEvent",
          recurrenceJson: draft.recurrence ? JSON.stringify(draft.recurrence) : null,
          sourceProjectId: target.sourceProjectId,
          title: draft.title.trim(),
          schedule,
          location: draft.location
        })
      );
      return outcome.status === "applied";
    },
    [
      calendarMutation.run,
      defaultTargetId,
      mutate,
      runMutation,
      targets
    ]
  );

  const deleteEvent = useCallback(
    async (ref: SharedSurfaceRecordRef, occurrence: string | null = null) => {
      const event = context.calendarSource.events.find(isRecord(ref));
      const spaceId = event?.spaceId;
      if (!event || !spaceId) {
        await calendarMutation.run(() =>
          Promise.reject(new Error("This event is unavailable right now."))
        );
        return;
      }
      await runMutation(calendarMutation, async () =>
        mutate(spaceId, {
          kind: "deleteEvent",
          itemId: event.id,
          sourceProjectId: event.projectId ?? null,
          occurrence
        })
      );
    },
    [context.calendarSource.events, mutate, runMutation]
  );

  const endAfterStartMoves = useCallback(
    async (startAt: string, endAt: string, movedStartAt: string) => {
      const instant = (value: string) => toIso(value.length === 10 ? `${value}T00:00` : value);
      const moved = await shellAdapter.eventEndAfterStartMoves({
        startAt: instant(startAt),
        endAt: instant(endAt),
        movedStartAt: instant(movedStartAt),
        timezone: deviceTimeZone()
      });
      return moved.endAt ? isoToDateTimeLocalInput(moved.endAt).slice(0, endAt.length) : endAt;
    },
    [shellAdapter]
  );

  const moveToTime = useCallback(
    async ({ type, recordId, spaceId, sourceProjectId, occurrence }: SharedSurfaceTimeMove, at: string) =>
      (await (type === "tasks"
        ? runMutation(taskMutation, () => mutate(spaceId, { kind: "rescheduleTask", itemId: recordId, sourceProjectId, at, occurrence }))
        : runMutation(reminderMutation, () =>
          mutate(spaceId, { kind: "snoozeReminder", reminderId: recordId, sourceProjectId, until: { kind: "at", at }, occurrence })))).status === "applied",
    [mutate, runMutation]
  );

  const calendarRuntime = useMemo<CalendarViewModel>(
    () => ({
      context: context.calendarSource.context,
      contextLabel: calendarContextLabelByContext[context.kind],
      projection: calendarProjection,
      weekFailed: !week.data && week.isError,
      shiftWeek: (weeks) => {
        const weekOf = weeks < 0 ? calendarProjection?.previous : calendarProjection?.next;
        if (weekOf) {
          setShown({ weekOf, day: null });
        }
      },
      selectDate: (day) => setShown((current) => ({ ...current, day }))
    }),
    [calendarProjection, context.calendarSource.context, context.kind, week.data, week.isError]
  );

  const tasks = useMemo(
    () =>
      buildTaskSurfaceState(context, context.taskSource, {
        defaultTargetId,
        targets,
        capturePreview,
        mutationState: taskMutation,
        createTask,
        completeTask,
        reopenTask,
        deleteTask
      }),
    [
      completeTask,
      capturePreview,
      context,
      context.taskSource,
      createTask,
      defaultTargetId,
      deleteTask,
      reopenTask,
      targets,
      taskMutation.errorMessage,
      taskMutation.isMutating
    ]
  );

  const reminders = useMemo(
    () =>
      buildReminderSurfaceState(context, context.reminderSource, {
        defaultTargetId,
        targets,
        capturePreview,
        mutationState: reminderMutation,
        createReminder,
        dismissReminder,
        snoozeReminder,
        deleteReminder
      }),
    [
      context,
      context.reminderSource,
      capturePreview,
      createReminder,
      defaultTargetId,
      deleteReminder,
      dismissReminder,
      snoozeReminder,
      reminderMutation.errorMessage,
      reminderMutation.isMutating,
      targets
    ]
  );

  return {
    context,
    capturePreview,
    calendarRuntime,
    calendarUnread: context.calendarSource.unread,
    calendarMutations: {
      targets,
      defaultTargetId,
      isMutating: calendarMutation.isMutating,
      errorMessage: calendarMutation.errorMessage,
      selectedEventId,
      selectedEventStatus,
      createEvent,
      endAfterStartMoves,
      deleteEvent
    },
    tasks,
    reminders,
    moveToTime
  };
};

const buildTaskSurfaceState = (
  context: SharedSurfaceContext,
  source: SharedTaskSource,
  actions: {
    defaultTargetId: string;
    targets: SharedSurfaceTargetOption[];
    capturePreview: SharedSurfaceRuntime["capturePreview"];
    mutationState: SharedSurfaceMutationState;
    createTask: (draft: SharedSurfaceTaskDraft) => Promise<boolean>;
    completeTask: (ref: SharedSurfaceRecordRef) => Promise<void>;
    reopenTask: (ref: SharedSurfaceRecordRef) => Promise<void>;
    deleteTask: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
  }
): SharedTaskSurfaceState => {
  if (source.kind === "deferred") {
    return source;
  }

  const projection = projectTasks(source.records, { scope: RELEVANT_ONLY_SCOPE });
  const surfaceLabel = taskHeadingByContext[context.kind];
  const selectedTaskId = context.selectedItem?.kind === "task" ? context.selectedItem.id : null;
  const selectedTaskStatus = selectedTaskId
    ? source.records.some((record) => record.id === selectedTaskId)
      ? "Selected task restored from search."
      : "The requested task is missing or inaccessible. Select another task from the list."
    : null;

  return {
    kind: "available",
    heading: surfaceLabel,
    listLabel: `${context.heading} tasks`,
    summaryLabel: `${projection.openTasks} open tasks`,
    emptyStateLabel: context.emptyStateLabel,
    records: source.records,
    projection,
    targets: actions.targets,
    defaultTargetId: actions.defaultTargetId,
    isMutating: actions.mutationState.isMutating,
    errorMessage: actions.mutationState.errorMessage,
    selectedTaskId,
    selectedTaskStatus,
    capturePreview: actions.capturePreview,
    createTask: actions.createTask,
    completeTask: actions.completeTask,
    reopenTask: actions.reopenTask,
    deleteTask: actions.deleteTask
  };
};

const buildReminderSurfaceState = (
  context: SharedSurfaceContext,
  source: SharedReminderSource,
  actions: {
    defaultTargetId: string;
    targets: SharedSurfaceTargetOption[];
    capturePreview: SharedSurfaceRuntime["capturePreview"];
    mutationState: SharedSurfaceMutationState;
    createReminder: (draft: SharedSurfaceReminderDraft) => Promise<boolean>;
    dismissReminder: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
    snoozeReminder: (ref: SharedSurfaceRecordRef, until: ReminderSnoozeDto) => Promise<void>;
    deleteReminder: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
  }
): SharedReminderSurfaceState => {
  if (source.kind === "deferred") {
    return source;
  }

  const projection = projectReminders(source.records, { scope: RELEVANT_ONLY_SCOPE });
  const surfaceLabel = reminderHeadingByContext[context.kind];
  const selectedReminderId = context.selectedItem?.kind === "reminder" ? context.selectedItem.id : null;
  const selectedReminderStatus = selectedReminderId
    ? source.records.some((record) => record.id === selectedReminderId)
      ? "Selected reminder restored from search."
      : "The requested reminder is missing or inaccessible. Select another reminder from the list."
    : null;

  return {
    kind: "available",
    heading: surfaceLabel,
    listLabel: `${context.heading} reminders`,
    summaryLabel: `${projection.activeReminders} active reminders`,
    emptyStateLabel: context.emptyStateLabel,
    records: source.records,
    projection,
    targets: actions.targets,
    defaultTargetId: actions.defaultTargetId,
    isMutating: actions.mutationState.isMutating,
    errorMessage: actions.mutationState.errorMessage,
    selectedReminderId,
    selectedReminderStatus,
    capturePreview: actions.capturePreview,
    createReminder: actions.createReminder,
    dismissReminder: actions.dismissReminder,
    snoozeReminder: actions.snoozeReminder,
    deleteReminder: actions.deleteReminder
  };
};

const resolveDefaultTargetId = (
  context: SharedSurfaceContext,
  targets: SharedSurfaceTargetOption[]
): string => {
  const projectTarget = context.activeProjectId
    ? targets.find((target) => target.sourceProjectId === context.activeProjectId)
    : null;
  if (projectTarget) {
    return projectTarget.id;
  }
  const spaceId = context.parentSpaceId ?? context.defaultSpaceId ?? context.scopeId;
  const spaceTarget = targets.find((target) => target.spaceId === spaceId && target.sourceProjectId === null);
  return spaceTarget?.id ?? targets[0]?.id ?? "";
};

const isRecord = ({ spaceId, recordId }: SharedSurfaceRecordRef) => (record: { id: string; spaceId?: string | null }) =>
  record.id === recordId && (record.spaceId ?? null) === spaceId;

const resolveTarget = (
  targets: SharedSurfaceTargetOption[],
  targetId: string,
  defaultTargetId: string
): SharedSurfaceTargetOption | null => {
  return (
    targets.find((target) => target.id === targetId) ??
    targets.find((target) => target.id === defaultTargetId) ??
    targets[0] ??
    null
  );
};

const toIso = (value: string): string => {
  const date = zonedWallClockInstant(value) ?? new Date(value);
  if (Number.isNaN(date.getTime())) {
    throw new Error("Invalid date value provided.");
  }
  return date.toISOString();
};

const seenDue = ({ due }: TaskRecord): string | null => (due ? (due.kind === "at" ? due.at : due.date) : null);

const toIsoOrNull = (value: string | null): string | null =>
  value && value.trim().length > 0 ? toIso(value) : null;

const eventScheduleFromForm = (
  draft: SharedSurfaceEventDraftInput
): SpaceOperationalEventScheduleDto => {
  if (!draft.allDay) {
    return {
      kind: "at",
      startAt: toIso(draft.startAt),
      endAt: toIsoOrNull(draft.endAt),
      timezone: draft.timezone
    };
  }
  const startDate = draft.startAt.trim();
  const endDate = draft.endAt?.trim() || startDate;
  if (!startDate || endDate < startDate) {
    throw new Error("Invalid date value provided.");
  }
  return { kind: "date", startDate, endDate };
};

const taskDueFromForm = (
  date: string | null,
  time: string | null
): CaptureTaskDueDto | null => {
  const day = date?.trim() ?? "";
  const clock = time?.trim() ?? "";
  if (!day) {
    if (clock) {
      throw new Error("Add a due date to go with the time.");
    }
    return null;
  }
  return clock ? { kind: "at", at: toIso(`${day}T${clock}`) } : { kind: "date", date: day };
};
