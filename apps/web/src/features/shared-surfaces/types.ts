import type { CaptureRecurrenceDto, ReminderSnoozeDto } from "@facets/contracts";
import type {
  CapturePreviewResultDto,
  CaptureSurfaceScopeDto,
  SpaceOperationalMutationDto
} from "@facets/contracts";
import type { CalendarContext, CalendarEventDraft } from "../../domains/calendar";
import type { ReminderProjection, ReminderRecord } from "../../domains/reminder";
import type { TaskProjection, TaskRecord } from "../../domains/task";
import type { CalendarViewModel } from "../calendar";
import type { SpaceOperationalMutationOutcome } from "./runtime/useSpaceOperationalSurfaces";

export type SharedSurfaceContextKind = "home" | "space" | "project";

export interface SharedSurfaceProjectNames {
  [sourceProjectId: string]: string;
}

export interface SharedSurfaceContextBase {
  kind: SharedSurfaceContextKind;
  scopeId: string;
  heading: string;
  parentSpaceId?: string;
  defaultSpaceId?: string;
  parentSpaceName?: string;
  activeProjectId?: string;
  activeProjectName?: string;
  emptyStateLabel: string;
  unavailableStateLabel?: string;
  selectedItem?: SharedSurfaceSelectedItem | null;
}

export interface SharedSurfaceSelectedItem {
  id: string;
  kind: "task" | "event" | "reminder";
}

export interface SharedSurfaceTargetOption {
  id: string;
  label: string;
  spaceId: string;
  sourceProjectId: string | null;
}

export type SharedSurfaceMutate = (
  spaceId: string,
  mutation: SpaceOperationalMutationDto
) => Promise<SpaceOperationalMutationOutcome>;

export interface SharedSurfaceMutationConfig {
  targets: SharedSurfaceTargetOption[];
  mutate: SharedSurfaceMutate;
  previewCapture?: SharedSurfaceCapturePreview;
}

export type SharedSurfaceCapturePreview = (
  text: string,
  scope: CaptureSurfaceScopeDto
) => Promise<CapturePreviewResultDto>;

export interface SharedSurfaceUnreadNotice {
  reading: boolean;
  copy: string;
}

export interface SharedSurfaceUnreadPanel {
  title: string;
  copy: string;
}

export interface SharedCalendarSource {
  context: CalendarContext;
  events: CalendarEventDraft[];
  unread: SharedSurfaceUnreadPanel | null;
}

export type SharedTaskSource =
  | {
      kind: "available";
      records: TaskRecord[];
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export type SharedReminderSource =
  | {
      kind: "available";
      records: ReminderRecord[];
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export interface SharedSurfaceContext extends SharedSurfaceContextBase {
  calendarSource: SharedCalendarSource;
  taskSource: SharedTaskSource;
  reminderSource: SharedReminderSource;
  mutationConfig: SharedSurfaceMutationConfig;
}

export interface SharedSurfaceTaskDraft {
  recurrence?: CaptureRecurrenceDto | null;
  targetId: string;
  title: string;
  priority: string | null;
  dueDate: string | null;
  dueTime: string | null;
}

export interface SharedSurfaceReminderDraft {
  recurrence?: CaptureRecurrenceDto | null;
  targetId: string;
  title: string;
  remindAt: string;
  location: string | null;
}

export interface SharedSurfaceEventDraftInput {
  recurrence?: CaptureRecurrenceDto | null;
  targetId: string;
  title: string;
  allDay: boolean;
  startAt: string;
  endAt: string | null;
  timezone: string | null;
  location: string | null;
  alertAt: string | null;
}

export type SharedTaskSurfaceState =
  | {
      kind: "available";
      heading: string;
      listLabel: string;
      summaryLabel: string;
      emptyStateLabel: string;
      records?: TaskRecord[];
      projection: TaskProjection;
      targets?: SharedSurfaceTargetOption[];
      defaultTargetId?: string;
      isMutating?: boolean;
      errorMessage?: string | null;
      selectedTaskId?: string | null;
      selectedTaskStatus?: string | null;
      capturePreview?: SharedSurfaceCapturePreviewConfig;
      createTask?: (draft: SharedSurfaceTaskDraft) => Promise<boolean>;
      completeTask?: (ref: SharedSurfaceRecordRef) => Promise<void>;
      reopenTask?: (ref: SharedSurfaceRecordRef) => Promise<void>;
      deleteTask?: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export type SharedReminderSurfaceState =
  | {
      kind: "available";
      heading: string;
      listLabel: string;
      summaryLabel: string;
      emptyStateLabel: string;
      records?: ReminderRecord[];
      projection: ReminderProjection;
      targets?: SharedSurfaceTargetOption[];
      defaultTargetId?: string;
      isMutating?: boolean;
      errorMessage?: string | null;
      selectedReminderId?: string | null;
      selectedReminderStatus?: string | null;
      capturePreview?: SharedSurfaceCapturePreviewConfig;
      createReminder?: (draft: SharedSurfaceReminderDraft) => Promise<boolean>;
      dismissReminder?: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
      snoozeReminder?: (ref: SharedSurfaceRecordRef, until: ReminderSnoozeDto) => Promise<void>;
      deleteReminder?: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export interface SharedSurfaceRuntime {
  context: SharedSurfaceContext;
  capturePreview: SharedSurfaceCapturePreviewConfig;
  calendarRuntime: CalendarViewModel;
  calendarUnread: SharedSurfaceUnreadPanel | null;
  calendarMutations: {
    targets: SharedSurfaceTargetOption[];
    defaultTargetId: string;
    isMutating: boolean;
    errorMessage: string | null;
    selectedEventId: string | null;
    selectedEventStatus: string | null;
    createEvent: (draft: SharedSurfaceEventDraftInput) => Promise<boolean>;
    endAfterStartMoves: (startAt: string, endAt: string, movedStartAt: string) => Promise<string>;
    deleteEvent: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
  };
  tasks: SharedTaskSurfaceState;
  reminders: SharedReminderSurfaceState;
  moveToTime: (item: SharedSurfaceTimeMove, at: string) => Promise<boolean>;
}

export interface SharedSurfaceRecordRef {
  spaceId: string | null;
  recordId: string;
}

export interface SharedSurfaceTimeMove extends SharedSurfaceRecordRef {
  type: "tasks" | "reminders";
  spaceId: string;
  sourceProjectId: string | null;
  occurrence?: string | null;
}

export interface SharedSurfaceCapturePreviewConfig {
  context: SharedSurfaceContextBase;
  previewCapture?: SharedSurfaceCapturePreview;
}
