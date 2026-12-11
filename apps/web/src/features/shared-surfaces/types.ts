import type { ReminderSnoozeDto, SpaceOperationalMutationDto } from "@facets/contracts";
import type { CalendarContext, CalendarEventDraft } from "../../domains/calendar";
import type { ReminderProjection, ReminderRecord } from "../../domains/reminder";
import type { TaskProjection, TaskRecord, TaskScope } from "../../domains/task";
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
  emptyStateLabel: string;
  unavailableStateLabel?: string;
  selectedItem?: SharedSurfaceSelectedItem | null;
}

export interface SharedSurfaceSelectedItem {
  id: string;
  kind: "task" | "event" | "reminder";
}

export type SharedSurfaceMutate = (
  spaceId: string,
  mutation: SpaceOperationalMutationDto
) => Promise<SpaceOperationalMutationOutcome>;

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
  mutate: SharedSurfaceMutate;
}

export type SharedTaskSurfaceState =
  | {
      kind: "available";
      contextKind: SharedSurfaceContextKind;
      listLabel: string;
      emptyStateLabel: string;
      records?: TaskRecord[];
      projection: TaskProjection;
      isMutating?: boolean;
      errorMessage?: string | null;
      selectedTaskId?: string | null;
      selectedTaskStatus?: string | null;
      completeTask?: (ref: SharedSurfaceRecordRef) => Promise<void>;
      reopenTask?: (ref: SharedSurfaceRecordRef) => Promise<void>;
      deleteTask?: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
      assignTask?: (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => Promise<void>;
      setScope?: (scope: TaskScope) => void;
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export type SharedReminderSurfaceState =
  | {
      kind: "available";
      listLabel: string;
      emptyStateLabel: string;
      records?: ReminderRecord[];
      projection: ReminderProjection;
      isMutating?: boolean;
      errorMessage?: string | null;
      selectedReminderId?: string | null;
      selectedReminderStatus?: string | null;
      dismissReminder?: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
      snoozeReminder?: (ref: SharedSurfaceRecordRef, until: ReminderSnoozeDto) => Promise<void>;
      deleteReminder?: (ref: SharedSurfaceRecordRef, onlyThisOne?: boolean) => Promise<void>;
      assignReminder?: (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => Promise<void>;
      setScope?: (scope: TaskScope) => void;
    }
  | {
      kind: "deferred";
      title: string;
      copy: string;
    };

export interface SharedSurfaceRuntime {
  context: SharedSurfaceContext;
  calendarRuntime: CalendarViewModel;
  calendarUnread: SharedSurfaceUnreadPanel | null;
  calendarMutations: {
    isMutating: boolean;
    errorMessage: string | null;
    selectedEventId: string | null;
    selectedEventStatus: string | null;
    deleteEvent: (ref: SharedSurfaceRecordRef, occurrence?: string | null) => Promise<void>;
    assignEvent: (ref: SharedSurfaceRecordRef, assigneeMemberIds: string[]) => Promise<void>;
  };
  tasks: SharedTaskSurfaceState;
  reminders: SharedReminderSurfaceState;
  scope: TaskScope;
  setScope: (scope: TaskScope) => void;
  changeItem: (item: SharedSurfaceItemRef, change: SharedSurfaceItemChange) => Promise<boolean>;
}

export interface SharedSurfaceRecordRef {
  spaceId: string | null;
  recordId: string;
}

export interface SharedSurfaceItemRef extends SharedSurfaceRecordRef {
  type: "calendar" | "tasks" | "reminders";
  spaceId: string;
  sourceProjectId: string | null;
  occurrence?: string | null;
}

export type SharedSurfaceItemChange =
  | { kind: "done" }
  | { kind: "snooze"; until: ReminderSnoozeDto }
  | { kind: "move"; at: string }
  | { kind: "delete"; onlyThisOne: boolean };
