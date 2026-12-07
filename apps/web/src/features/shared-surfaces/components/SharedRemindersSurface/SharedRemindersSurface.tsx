import { useState } from "react";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import type { SharedReminderSurfaceState } from "../../types";
import type { HomeReminderView } from "../../../../domains/reminder";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";
import { SharedReminderRow } from "./SharedReminderRow";
import { SharedRemindersEmptyState } from "./SharedRemindersEmptyState";
import { SurfaceTopRow, useDeleteWithUndo } from "../SurfaceList/SurfaceList";

interface SharedRemindersSurfaceProps {
  readOnly?: boolean;
  state: SharedReminderSurfaceState;
}

const reminderKey = (reminder: HomeReminderView) => `${reminder.spaceId}/${reminder.id}`;

export const SharedRemindersSurface = ({ readOnly = false, state }: SharedRemindersSurfaceProps) => {
  const [showDone, setShowDone] = useState(false);
  const [deleting, setDeleting] = useState<HomeReminderView | null>(null);
  const undo = useDeleteWithUndo();

  if (state.kind === "deferred") {
    return <SharedDeferredSurface copy={state.copy} title={state.title} />;
  }

  const deleteReminder = (reminder: HomeReminderView, onlyThisOne = false) => {
    setDeleting(null);
    undo.remove({
      key: reminderKey(reminder),
      title: reminder.title,
      commit: () => void state.deleteReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id }, onlyThisOne)?.catch(() => undefined)
    });
  };
  const shown = state.projection.reminders.filter(
    (reminder) => reminderKey(reminder) !== undo.deletingKey && (showDone || !reminder.isDismissed)
  );

  return (
    <section className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle">
      <SurfaceTopRow
        add={readOnly ? null : "reminder"}
        count={`${state.projection.activeReminders} active`}
        showDone={showDone}
        onShowDone={setShowDone}
        scope={state.projection.scope}
        onScope={state.setScope}
      />
      {state.errorMessage || state.selectedReminderStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {state.errorMessage ?? state.selectedReminderStatus}
        </p>
      ) : null}
      {shown.length === 0 ? (
        <SharedRemindersEmptyState label={state.emptyStateLabel} />
      ) : (
        <ul className="m-0 grid list-none gap-xs p-0" aria-label={state.listLabel}>
          {shown.map((reminder) => (
            <SharedReminderRow
              key={reminderKey(reminder)}
              disabled={readOnly}
              busy={state.isMutating}
              selected={state.selectedReminderId === reminder.id}
              reminder={reminder}
              onDismiss={() => void state.dismissReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id })?.catch(() => undefined)}
              onSnooze={(until) => void state.snoozeReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id }, until)?.catch(() => undefined)}
              onDelete={() => (reminder.recurrenceLabel ? setDeleting(reminder) : deleteReminder(reminder))}
              onAssign={
                state.assignReminder
                  ? (assigneeMemberIds) =>
                      void state.assignReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id }, assigneeMemberIds)?.catch(() => undefined)
                  : undefined
              }
            />
          ))}
        </ul>
      )}
      {undo.slip}
      {deleting ? (
        <RepeatDeleteDialog
          kind="reminder"
          title={deleting.title}
          repeats={deleting.recurrenceLabel}
          onCancel={() => setDeleting(null)}
          onDelete={(onlyThisOne) => deleteReminder(deleting, onlyThisOne)}
        />
      ) : null}
    </section>
  );
};
