import type { SpaceOperationalAssigneeDto } from "@facets/contracts";

export type ReminderStatus = "scheduled" | "completed" | "dismissed" | "unavailable";
export type ReminderScope = "relevant" | "all";

export interface ReminderRecord {
  id: string;
  title: string;
  status: ReminderStatus;
  remindAt?: string;
  reminderTimeText: string;
  updatedAt?: string | null;
  recurrenceText?: string | null;
  location?: string | null;
  spaceId?: string | null;
  spaceName?: string | null;
  projectId?: string | null;
  projectName?: string | null;
  assignees?: SpaceOperationalAssigneeDto[];
  relevance: ReminderScope;
}

export interface HomeReminderView {
  id: string;
  spaceId: string | null;
  title: string;
  status: ReminderStatus;
  reminderTimeLabel: string;
  recurrenceLabel: string | null;
  locationLabel: string | null;
  contextLabel: string | null;
  assignees: SpaceOperationalAssigneeDto[];
  isDismissed: boolean;
}

export interface ReminderProjection {
  scope: ReminderScope;
  reminders: HomeReminderView[];
  totalReminders: number;
  activeReminders: number;
}
