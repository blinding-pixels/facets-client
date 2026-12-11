import type { IsoTimestamp } from "./common";
import type {
  SpaceBillingFreezeReasonDto,
  SpaceBillingStateDto,
  SpaceMembershipStatusDto
} from "./spaces-read-model";

export type {
  DismissShellQuickThoughtRequestDto,
  LegalPageKindDto,
  MarkShellNotificationReadRequestDto,
  NotificationSoundDto,
  NotificationSoundSaveRequestDto,
  QueryShellProfileRequestDto,
  QueryShellProfileResponseDto,
  ShellMutationResultDto,
  ShellMutationStatusDto,
  ShellProfileDto,
} from "../generated/shell-search";

export type ShellContextKind = "home" | "space" | "project";
export type ShellSectionId = "hub" | "calendar" | "tasks" | "reminders" | "timeline";

export const FACETS_SHELL_COMMANDS = {
  sendFeedback: "facets_feedback_send",
  openLegalPage: "facets_shell_open_legal_page",
  saveNotificationSound: "facets_notification_sound_save",
  queryProfile: "facets_shell_query_profile",
  markNotificationRead: "facets_shell_mark_notification_read",
  dismissQuickThought: "facets_shell_dismiss_quick_thought",
  setMenuShortcuts: "facets_window_set_menu_shortcuts",
  installUpdate: "facets_app_install_update"
} as const;

export const FACETS_SHELL_EVENTS = {
  openFeedback: "facets://open-feedback",
  appStatusToast: "facets://app-status-toast",
  flushPendingSaves: "facets://flush-pending-saves",
  openLegalNotices: "facets://open-legal-notices",
  menuShortcut: "facets://menu-shortcut",
  backgroundStatus: "facets://background-status",
  backgroundNotificationRoute: "facets://background-notification-route",
  runtimeStatus: "facets://runtime-status"
} as const;

export interface BackgroundNotificationRouteEventDto {
  notificationId: string;
  routePath: string;
  spaceId: string | null;
}

export type MenuShortcut =
  | "capture"
  | "new-document"
  | "upload-file"
  | "export-markdown"
  | "export-pdf"
  | "export-word"
  | "home"
  | "search"
  | "notifications"
  | "quick-thoughts"
  | "settings"
  | "sidebar";

export interface ShellSection {
  id: ShellSectionId;
  label: string;
}

export const HOME_SHELL_SECTIONS: ReadonlyArray<ShellSection> = [
  { id: "hub", label: "Hub" },
  { id: "calendar", label: "Calendar" },
  { id: "tasks", label: "Tasks" },
  { id: "reminders", label: "Reminders" },
  { id: "timeline", label: "Timeline" }
];

export interface ShellSpaceItem {
  id: string;
  name: string;
  colorTone: "primary" | "blue" | "green" | "muted";
  membershipStatus?: SpaceMembershipStatusDto;
  cloudCleanupStatus?: "in-progress" | "done" | "needs-attention";
  canDelete?: boolean;
  canPublish?: boolean;
  billingFreezeReason?: SpaceBillingFreezeReasonDto | null;
  billingState?: SpaceBillingStateDto;
  canManageBilling?: boolean;
  workspaceId?: string | null;
}

export interface ShellProfile {
  initials: string;
  name: string;
}

export interface ShellNotificationDto {
  notificationId: string;
  title: string;
  summary: string | null;
  createdAt: IsoTimestamp;
  readAt: IsoTimestamp | null;
  routePath: string;
  spaceId: string | null;
  sourceProjectId: string | null;
}

export interface ShellQuickThoughtDto {
  itemId: string;
  text: string;
  createdAt: IsoTimestamp;
  spaceId: string;
  sourceProjectId: string | null;
}

export interface AppStatusToastEventDto {
  message: string;
}
