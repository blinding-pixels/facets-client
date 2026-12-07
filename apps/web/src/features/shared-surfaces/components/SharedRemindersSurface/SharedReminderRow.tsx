import type { ReminderSnoozeDto } from "@facets/contracts";
import type { HomeReminderView } from "../../../../domains/reminder";
import { BusyButton } from "../../../../ui/BusyButton";
import { ReminderTimeActions } from "../ReminderTimeActions/ReminderTimeActions";
import { AssigneePicker } from "../AssigneePicker";

interface SharedReminderRowProps {
  busy?: boolean;
  disabled?: boolean;
  selected?: boolean;
  reminder: HomeReminderView;
  onDismiss: () => void;
  onSnooze: (until: ReminderSnoozeDto) => void;
  onDelete: () => void;
  onAssign?: (assigneeMemberIds: string[]) => void;
}

export const SharedReminderRow = ({
  busy = false,
  disabled = false,
  selected = false,
  reminder,
  onDismiss,
  onSnooze,
  onDelete,
  onAssign
}: SharedReminderRowProps) => (
  <li
    aria-current={selected ? "true" : undefined}
    className={`rounded-control border px-sm py-sm ${
      selected
        ? "selected-ribbon border-border-muted"
        : "border-border-muted bg-surface-highest"
    }`}
  >
    <div className="flex items-start justify-between gap-sm">
      <div className="grid gap-2xs">
        <p className="m-0 text-body-sm font-semibold text-text">{reminder.title}</p>
        <p className="m-0 text-label-sm text-text-secondary">
          {[reminder.contextLabel, reminder.reminderTimeLabel].filter(Boolean).join(" • ")}
        </p>
        {reminder.locationLabel ? (
          <p className="m-0 text-label-sm text-text-secondary">{reminder.locationLabel}</p>
        ) : null}
      </div>
      <div className="grid justify-items-end gap-2xs text-right">
        <p className="m-0 text-label-sm font-bold text-text-secondary">{reminder.status}</p>
        {reminder.recurrenceLabel ? (
          <p className="m-0 text-label-sm text-text-secondary">{reminder.recurrenceLabel}</p>
        ) : null}
      </div>
    </div>
    <div className="mt-sm flex flex-wrap gap-xs">
      {!reminder.isDismissed ? (
        <ReminderTimeActions
          title={reminder.title}
          disabled={disabled}
          busy={busy}
          onSnooze={onSnooze}
          onClear={onDismiss}
        />
      ) : null}
      {onAssign && reminder.spaceId ? (
        <AssigneePicker spaceId={reminder.spaceId} assignees={reminder.assignees} disabled={disabled} busy={busy} onAssign={onAssign} />
      ) : null}
      <BusyButton
        type="button"
        disabled={disabled}
        busy={busy}
        className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text-secondary"
        onClick={onDelete}
      >
        Delete
      </BusyButton>
    </div>
  </li>
);
