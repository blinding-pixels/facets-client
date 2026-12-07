import type { HomeReminderView, ReminderProjection, ReminderRecord, ReminderScope, ReminderStatus } from "./types";

const statusRank: Record<ReminderStatus, number> = {
  unavailable: 0,
  scheduled: 0,
  completed: 1,
  dismissed: 2
};

export const isReminderPending = (status: ReminderStatus): boolean => status === "scheduled";

export const projectReminder = (reminder: ReminderRecord): HomeReminderView => {
  const contextLabel = reminder.projectName ?? reminder.spaceName ?? null;

  return {
    id: reminder.id,
    spaceId: reminder.spaceId ?? null,
    title: reminder.title,
    status: reminder.status,
    reminderTimeLabel: reminder.reminderTimeText,
    recurrenceLabel: reminder.recurrenceText?.trim() || null,
    locationLabel: reminder.location?.trim() || null,
    contextLabel,
    assignees: reminder.assignees ?? [],
    isDismissed: reminder.status === "dismissed" || reminder.status === "completed"
  };
};

export const sortHomeReminders = (reminders: HomeReminderView[]): HomeReminderView[] =>
  [...reminders].sort((left, right) => {
    const statusDelta = statusRank[left.status] - statusRank[right.status];
    if (statusDelta !== 0) {
      return statusDelta;
    }

    const timeDelta = left.reminderTimeLabel.localeCompare(right.reminderTimeLabel);
    if (timeDelta !== 0) {
      return timeDelta;
    }

    return left.title.localeCompare(right.title) || left.id.localeCompare(right.id);
  });

export const projectReminders = (
  reminders: ReminderRecord[],
  options: { scope: ReminderScope }
): ReminderProjection => {
  const projectedReminders = reminders
    .filter((reminder) => options.scope === "all" || reminder.relevance === "relevant")
    .map(projectReminder);
  const sortedReminders = sortHomeReminders(projectedReminders);

  return {
    scope: options.scope,
    reminders: sortedReminders,
    totalReminders: sortedReminders.length,
    activeReminders: sortedReminders.filter((reminder) => isReminderPending(reminder.status)).length
  };
};
