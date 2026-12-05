import type { HomeReadModelNotificationDto } from "@facets/contracts";
import type { CalendarEventDraft } from "../calendar";
import type { ReminderRecord } from "../reminder";
import type { TaskRecord } from "../task";

export interface HomeOperationalFeedSource {
  events: CalendarEventDraft[];
  tasks: TaskRecord[];
  reminders: ReminderRecord[];
}

export interface HomeStreamRecordsOptions {
  operationalSource: HomeOperationalFeedSource;
  notifications: HomeReadModelNotificationDto[];
  referenceDate: Date;
}
