import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { ReminderSnoozeDto, SpaceOperationalMutationDto } from "@facets/contracts";
import { projectCalendarWeek } from "../../domains/calendar";
import { projectReminders, type ReminderRecord } from "../../domains/reminder";
import { projectTasks, type TaskRecord, type TaskScope } from "../../domains/task";
import type { CalendarViewModel } from "../calendar";
import { spaceOperationalMutationFailure } from "../../platform/failures";
import { useFailureReport } from "../../ui/error-slip";
import { usePlatform } from "../../platform/context";
import { facetsSounds } from "../../ui/sounds/facetsSounds";
import { useWallClock } from "../../platform/runtime";
import { deviceTimeZone } from "../../domains/date-time";
import { operationalDayQueryKeys } from "./queryKeys";
import { useSpaceOperationalSurfacesRuntime } from "./runtime/SpaceOperationalSurfacesProvider";
import type {
  SharedReminderSource,
  SharedReminderSurfaceState,
  SharedSurfaceContext,
  SharedSurfaceRuntime,
  SharedSurfaceRecordRef,
  SharedSurfaceItemChange,
  SharedSurfaceItemRef,
  SharedTaskSource,
  SharedTaskSurfaceState
} from "./types";
import type { SpaceOperationalMutationOutcome } from "./runtime/useSpaceOperationalSurfaces";

const calendarContextLabelByContext = {
  home: "Your Spaces",
  space: "Space",
  project: "Project"
} as const;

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
  const mutate = context.mutate;
  const resetKey = `${context.kind}:${context.scopeId}`;
  const { sharedSurfacesAdapter } = usePlatform();
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const revision = useSyncExternalStore(surfaces.subscribeAll, surfaces.allRevision, surfaces.allRevision);
  const [shown, setShown] = useState<{ weekOf: string | null; day: string | null }>({ weekOf: null, day: null });
  const [scope, setScope] = useState<TaskScope>("all");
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

  const spaceIds = useMemo(
    () => [...new Set(calendarRecords.flatMap((event) => (event.spaceId ? [event.spaceId] : [])))].sort(),
    [calendarRecords]
  );
  const now = useWallClock().getTime();
  const week = useQuery({
    enabled: calendarShown && !surfaces.isLoading,
    placeholderData: keepPreviousData,
    queryKey: [...operationalDayQueryKeys.all, { spaceIds, revision, now, weekOf: shown.weekOf }],
    queryFn: () =>
      sharedSurfacesAdapter.loadDay({ spaceIds, deviceTimeZone: deviceTimeZone(), range: { kind: "week", of: shown.weekOf } })
  });
  const calendarProjection = useMemo(
    () => (week.data ? projectCalendarWeek(week.data, calendarRecords, shown.day, scope) : null),
    [calendarRecords, scope, shown.day, week.data]
  );
  const selectedEventId = context.selectedItem?.kind === "event" ? context.selectedItem.id : null;
  const selectedEventStatus = useMemo(
    () =>
      selectedEventId
        ? context.calendarSource.events.some((event) => event.id === selectedEventId)
          ? "Showing the selected event."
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

  const completeTask = useCallback(
    async (ref: SharedSurfaceRecordRef) => {
      const task = taskRecords.find(isRecord(ref));
      const spaceId = task?.spaceId;
      if (!task || !spaceId) {
        await taskMutation.run(() => Promise.reject(new Error("This task is unavailable right now.")));
        return;
      }
      const outcome = await runMutation(taskMutation, async () =>
        mutate(spaceId, {
          kind: "completeTask",
          itemId: task.id,
          sourceProjectId: task.projectId ?? null,
          occurrence: task.recurrenceText ? seenDue(task) : null
        })
      );
      if (outcome.status === "applied") {
        facetsSounds.play("done");
      }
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

  const assignTask = useCallback(
    async (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => {
      const task = taskRecords.find(isRecord(ref));
      const spaceId = task?.spaceId;
      if (!task || !spaceId) {
        await taskMutation.run(() => Promise.reject(new Error("This task is unavailable right now.")));
        return;
      }
      await runMutation(taskMutation, async () =>
        mutate(spaceId, {
          kind: "assign",
          itemKind: "task",
          itemId: task.id,
          sourceProjectId: task.projectId ?? null,
          assigneeMemberIds
        })
      );
    },
    [mutate, runMutation, taskRecords]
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

  const assignReminder = useCallback(
    (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) =>
      changeReminder(ref, (reminder) => ({
        kind: "assign",
        itemKind: "reminder",
        itemId: reminder.id,
        sourceProjectId: reminder.projectId ?? null,
        assigneeMemberIds
      })),
    [changeReminder]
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

  const assignEvent = useCallback(
    async (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => {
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
          kind: "assign",
          itemKind: "calendar-event",
          itemId: event.id,
          sourceProjectId: event.projectId ?? null,
          assigneeMemberIds
        })
      );
    },
    [context.calendarSource.events, mutate, runMutation]
  );

  const changeItem = useCallback(
    async (item: SharedSurfaceItemRef, change: SharedSurfaceItemChange) => {
      const mutation = { tasks: taskMutation, reminders: reminderMutation, calendar: calendarMutation }[item.type];
      const outcome = await runMutation(mutation, () => mutate(item.spaceId, itemMutation(item, change)));
      if (outcome.status === "applied" && change.kind === "done") facetsSounds.play("done");
      return outcome.status === "applied";
    },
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
        scope,
        setScope,
        mutationState: taskMutation,
        completeTask,
        reopenTask,
        deleteTask,
        assignTask
      }),
    [
      assignTask,
      completeTask,
      context,
      context.taskSource,
      deleteTask,
      reopenTask,
      scope,
      taskMutation.errorMessage,
      taskMutation.isMutating
    ]
  );

  const reminders = useMemo(
    () =>
      buildReminderSurfaceState(context, context.reminderSource, {
        scope,
        setScope,
        mutationState: reminderMutation,
        dismissReminder,
        snoozeReminder,
        deleteReminder,
        assignReminder
      }),
    [
      assignReminder,
      context,
      context.reminderSource,
      deleteReminder,
      dismissReminder,
      snoozeReminder,
      reminderMutation.errorMessage,
      reminderMutation.isMutating,
      scope
    ]
  );

  return {
    context,
    calendarRuntime,
    calendarUnread: context.calendarSource.unread,
    calendarMutations: {
      isMutating: calendarMutation.isMutating,
      errorMessage: calendarMutation.errorMessage,
      selectedEventId,
      selectedEventStatus,
      deleteEvent,
      assignEvent
    },
    tasks,
    reminders,
    scope,
    setScope,
    changeItem
  };
};

const itemMutation = (
  { type, recordId, sourceProjectId, occurrence = null }: SharedSurfaceItemRef,
  change: SharedSurfaceItemChange
): SpaceOperationalMutationDto => {
  const one = change.kind === "delete" && !change.onlyThisOne ? null : occurrence;
  switch (change.kind) {
    case "done":
      return type === "reminders"
        ? { kind: "dismissReminder", reminderId: recordId, sourceProjectId, occurrence }
        : { kind: "completeTask", itemId: recordId, sourceProjectId, occurrence };
    case "snooze":
      return { kind: "snoozeReminder", reminderId: recordId, sourceProjectId, until: change.until, occurrence };
    case "move":
      return type === "tasks"
        ? { kind: "rescheduleTask", itemId: recordId, sourceProjectId, at: change.at, occurrence }
        : { kind: "snoozeReminder", reminderId: recordId, sourceProjectId, until: { kind: "at", at: change.at }, occurrence };
    case "delete":
      if (type === "reminders") return { kind: "deleteReminder", reminderId: recordId, sourceProjectId, occurrence: one };
      return type === "tasks"
        ? { kind: "deleteTask", itemId: recordId, sourceProjectId, occurrence: one }
        : { kind: "deleteEvent", itemId: recordId, sourceProjectId, occurrence: one };
  }
};

const buildTaskSurfaceState = (
  context: SharedSurfaceContext,
  source: SharedTaskSource,
  actions: {
    scope: TaskScope;
    setScope: (scope: TaskScope) => void;
    mutationState: SharedSurfaceMutationState;
    completeTask: (ref: SharedSurfaceRecordRef) => Promise<void>;
    reopenTask: (ref: SharedSurfaceRecordRef) => Promise<void>;
    deleteTask: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
    assignTask: (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => Promise<void>;
  }
): SharedTaskSurfaceState => {
  if (source.kind === "deferred") {
    return source;
  }

  const projection = projectTasks(source.records, { scope: actions.scope });
  const selectedTaskId = context.selectedItem?.kind === "task" ? context.selectedItem.id : null;
  const selectedTaskStatus = selectedTaskId
    ? source.records.some((record) => record.id === selectedTaskId)
      ? "Showing the selected task."
      : "The requested task is missing or inaccessible. Select another task from the list."
    : null;

  return {
    kind: "available",
    contextKind: context.kind,
    listLabel: context.kind === "home" ? "Tasks" : `${context.heading} tasks`,
    emptyStateLabel: context.emptyStateLabel,
    records: source.records,
    projection,
    isMutating: actions.mutationState.isMutating,
    errorMessage: actions.mutationState.errorMessage,
    selectedTaskId,
    selectedTaskStatus,
    completeTask: actions.completeTask,
    reopenTask: actions.reopenTask,
    deleteTask: actions.deleteTask,
    assignTask: actions.assignTask,
    setScope: actions.setScope
  };
};

const buildReminderSurfaceState = (
  context: SharedSurfaceContext,
  source: SharedReminderSource,
  actions: {
    scope: TaskScope;
    setScope: (scope: TaskScope) => void;
    mutationState: SharedSurfaceMutationState;
    dismissReminder: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
    snoozeReminder: (ref: SharedSurfaceRecordRef, until: ReminderSnoozeDto) => Promise<void>;
    deleteReminder: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
    assignReminder: (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => Promise<void>;
  }
): SharedReminderSurfaceState => {
  if (source.kind === "deferred") {
    return source;
  }

  const projection = projectReminders(source.records, { scope: actions.scope });
  const selectedReminderId = context.selectedItem?.kind === "reminder" ? context.selectedItem.id : null;
  const selectedReminderStatus = selectedReminderId
    ? source.records.some((record) => record.id === selectedReminderId)
      ? "Showing the selected reminder."
      : "The requested reminder is missing or inaccessible. Select another reminder from the list."
    : null;

  return {
    kind: "available",
    listLabel: context.kind === "home" ? "Reminders" : `${context.heading} reminders`,
    emptyStateLabel: context.emptyStateLabel,
    records: source.records,
    projection,
    isMutating: actions.mutationState.isMutating,
    errorMessage: actions.mutationState.errorMessage,
    selectedReminderId,
    selectedReminderStatus,
    dismissReminder: actions.dismissReminder,
    snoozeReminder: actions.snoozeReminder,
    deleteReminder: actions.deleteReminder,
    assignReminder: actions.assignReminder,
    setScope: actions.setScope
  };
};

const isRecord = ({ spaceId, recordId }: SharedSurfaceRecordRef) => (record: { id: string; spaceId?: string | null }) =>
  record.id === recordId && (record.spaceId ?? null) === spaceId;

const seenDue = ({ due }: TaskRecord): string | null => (due ? (due.kind === "at" ? due.at : due.date) : null);
