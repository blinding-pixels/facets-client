import type { CaptureRecurrenceDto, CapturePreviewResultDto, CaptureSurfaceScopeDto } from "@facets/contracts";
import { localDateInputValue, localTimeInputValue } from "../../../domains/home-read-model";
import type { SharedSurfaceContextBase, SharedSurfaceTargetOption } from "../types";

export type SharedSurfaceCaptureIntent = "calendar" | "task" | "reminder";

export interface SharedSurfaceCalendarPreviewFields {
  recurrence: CaptureRecurrenceDto | null;
  allDay?: boolean;
  alertAt?: string;
  endAt?: string;
  location?: string;
  startAt?: string;
  title?: string;
}

export interface SharedSurfaceTaskPreviewFields {
  recurrence: CaptureRecurrenceDto | null;
  assignees: string[];
  dueDate?: string;
  dueTime?: string;
  priority?: string;
  tags: string[];
  title?: string;
}

export interface SharedSurfaceReminderPreviewFields {
  recurrence: CaptureRecurrenceDto | null;
  location?: string;
  remindAt?: string;
  title?: string;
}

export type PreviewFieldsByIntent = {
  calendar: SharedSurfaceCalendarPreviewFields;
  task: SharedSurfaceTaskPreviewFields;
  reminder: SharedSurfaceReminderPreviewFields;
};

export type IntentPreviewMapping =
  | {
      kind: "applied";
      fields:
        | SharedSurfaceCalendarPreviewFields
        | SharedSurfaceTaskPreviewFields
        | SharedSurfaceReminderPreviewFields;
      message: string;
      warnings: string[];
    }
  | {
      kind: "unavailable" | "warning";
      message: string;
      warnings: string[];
    };

export const mapCapturePreviewToIntentFields = (
  intent: SharedSurfaceCaptureIntent,
  result: CapturePreviewResultDto
): IntentPreviewMapping => {
  const warnings = result.warnings.map((warning) => warning.message);
  if (result.kind === "unsupported") {
    return {
      kind: "unavailable",
      message: "Capture preview is unavailable. Manual entry still works.",
      warnings
    };
  }
  if (result.kind === "ambiguous" || hasAmbiguousIntentWarning(result)) {
    return {
      kind: "warning",
      message: "Capture preview is ambiguous. Review the wording or fill the form manually.",
      warnings
    };
  }

  if (intent === "calendar" && result.kind === "calendar-event") {
    return calendarMapping(result, warnings);
  }
  if (intent === "task" && result.kind === "task") {
    return taskMapping(result, warnings);
  }
  if (intent === "reminder" && result.kind === "reminder") {
    return reminderMapping(result, warnings);
  }

  return {
    kind: "warning",
    message: `Capture preview looked like ${previewKindLabel(result.kind)}. This form only fills ${intentLabel(intent)} fields.`,
    warnings
  };
};

export const captureScopeForTarget = (
  context: SharedSurfaceContextBase,
  target: SharedSurfaceTargetOption | undefined
): CaptureSurfaceScopeDto => {
  if (target?.sourceProjectId) {
    return {
      kind: "project",
      label: target.label,
      spaceId: target.spaceId,
      projectId: target.sourceProjectId
    };
  }
  if (target) {
    return {
      kind: "space",
      label: target.label,
      spaceId: target.spaceId
    };
  }
  if (context.kind === "project" && context.parentSpaceId && context.activeProjectId) {
    return {
      kind: "project",
      label: context.activeProjectName ?? context.heading,
      spaceId: context.parentSpaceId,
      projectId: context.activeProjectId
    };
  }
  if (context.kind === "space") {
    return { kind: "space", label: context.heading, spaceId: context.scopeId };
  }
  return { kind: "home", label: context.heading || "Home" };
};

const isoToLocalDateAndTime = (
  value: string | null | undefined
): { date: string; time: string } | null => {
  const parsed = value ? new Date(value) : null;
  if (!parsed || !Number.isFinite(parsed.getTime())) {
    return null;
  }
  return { date: localDateInputValue(parsed), time: localTimeInputValue(parsed) };
};

export const isoToDateTimeLocalInput = (value: string | null | undefined): string => {
  const local = isoToLocalDateAndTime(value);
  return local ? `${local.date}T${local.time}` : "";
};

export const previewSourceTextForIntent = (
  intent: SharedSurfaceCaptureIntent,
  sourceText: string
): string => `${intentPrefix(intent)} ${sourceText}`;

const calendarMapping = (
  result: Extract<CapturePreviewResultDto, { kind: "calendar-event" }>,
  warnings: string[]
): IntentPreviewMapping => {
  if (result.draft.kind !== "calendar-event") {
    return mismatchedDraftMapping(warnings);
  }
  const schedule = result.event.schedule ?? result.draft.schedule;
  const fields: SharedSurfaceCalendarPreviewFields = {
    recurrence: result.draft.recurrence ?? null,
    title: result.event.title || result.draft.title,
    ...(schedule?.kind === "date"
      ? { allDay: true, startAt: schedule.startDate, endAt: schedule.endDate }
      : {
          allDay: false,
          startAt: isoToDateTimeLocalInput(schedule?.startAt),
          endAt: isoToDateTimeLocalInput(schedule?.endAt)
        }),
    alertAt: isoToDateTimeLocalInput(result.event.alertAt),
    location: result.event.location ?? result.draft.location ?? undefined
  };
  return appliedMapping("Calendar preview filled. Review before creating the event.", fields, warnings);
};

const taskMapping = (
  result: Extract<CapturePreviewResultDto, { kind: "task" }>,
  warnings: string[]
): IntentPreviewMapping => {
  if (result.draft.kind !== "task") {
    return mismatchedDraftMapping(warnings);
  }
  const due = result.task.due;
  const dueAt = due?.kind === "at" ? isoToLocalDateAndTime(due.at) : null;
  const fields: SharedSurfaceTaskPreviewFields = {
    recurrence: result.draft.recurrence ?? null,
    assignees: result.task.assignees,
    dueDate: due?.kind === "date" ? due.date : dueAt?.date,
    dueTime: dueAt?.time,
    priority: result.task.priority ?? result.draft.priority ?? undefined,
    tags: result.task.tags,
    title: result.task.title || result.draft.title
  };
  const reviewWarnings = [...warnings];
  if (fields.assignees.length > 0) {
    reviewWarnings.push("Assignees aren't saved on shared tasks yet.");
  }
  if (fields.tags.length > 0) {
    reviewWarnings.push("Tags aren't saved on shared tasks yet.");
  }
  return appliedMapping("Task preview filled. Review before creating the task.", fields, reviewWarnings);
};

const reminderMapping = (
  result: Extract<CapturePreviewResultDto, { kind: "reminder" }>,
  warnings: string[]
): IntentPreviewMapping => {
  if (result.draft.kind !== "reminder") {
    return mismatchedDraftMapping(warnings);
  }
  const fields: SharedSurfaceReminderPreviewFields = {
    recurrence: result.draft.recurrence ?? null,
    location: result.reminder.location ?? result.draft.location ?? undefined,
    remindAt: isoToDateTimeLocalInput(result.reminder.remindAt ?? result.draft.remindAt),
    title: result.reminder.title || result.draft.title
  };
  return appliedMapping("Reminder preview filled. Review before creating the reminder.", fields, warnings);
};

const mismatchedDraftMapping = (warnings: string[]): IntentPreviewMapping => ({
  kind: "warning",
  message: "Capture preview payloads did not agree. Fill the form manually.",
  warnings,
});

const appliedMapping = (
  message: string,
  fields:
    | SharedSurfaceCalendarPreviewFields
    | SharedSurfaceTaskPreviewFields
    | SharedSurfaceReminderPreviewFields,
  warnings: string[]
): IntentPreviewMapping => ({
  kind: "applied",
  fields,
  message,
  warnings
});

const hasAmbiguousIntentWarning = (result: CapturePreviewResultDto): boolean =>
  result.warnings.some((warning) => warning.code === "intent_ambiguous");

const previewKindLabel = (kind: CapturePreviewResultDto["kind"]): string => {
  switch (kind) {
    case "calendar-event":
      return "a calendar event";
    case "task":
      return "a task";
    case "reminder":
      return "a reminder";
    case "thought":
      return "a thought";
    case "ambiguous":
      return "an ambiguous item";
    case "unsupported":
      return "an unsupported item";
  }
};

const intentLabel = (intent: SharedSurfaceCaptureIntent): string =>
  intent === "calendar" ? "calendar event" : intent;

const intentPrefix = (intent: SharedSurfaceCaptureIntent): string => {
  switch (intent) {
    case "calendar":
      return "event:";
    case "task":
      return "task:";
    case "reminder":
      return "reminder:";
  }
};
