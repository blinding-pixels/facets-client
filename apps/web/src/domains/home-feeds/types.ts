import type { HomeReadModelNotificationDto } from "@facets/contracts";
import type { CalendarEventDraft } from "../calendar";
import type { ReminderRecord } from "../reminder";
import type { TaskRecord } from "../task";

export interface HomeOperationalFeedSource {
  events: CalendarEventDraft[];
  tasks: TaskRecord[];
  reminders: ReminderRecord[];
}

export interface UserNotificationFeedRow {
  id: string;
  title: string;
  summary: string;
  createdAt: string;
  timestampText: string;
  read: boolean;
  spaceId: string | null;
}

export interface HomeStreamRecordsOptions {
  operationalSource: HomeOperationalFeedSource;
  notifications: HomeReadModelNotificationDto[];
  referenceDate: Date;
}
