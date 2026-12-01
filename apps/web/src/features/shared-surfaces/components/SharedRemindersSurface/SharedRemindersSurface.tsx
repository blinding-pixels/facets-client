import type { CaptureRecurrenceDto } from "@facets/contracts";
import type { FormEvent } from "react";
import { useCallback, useId, useState } from "react";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import { useIntentScopedCapturePreview } from "../../runtime/intentScopedPreview";
import type { SharedReminderSurfaceState, SharedSurfaceTargetOption } from "../../types";
import type { HomeReminderView } from "../../../../domains/reminder";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";
import { SharedReminderRow } from "./SharedReminderRow";
import { SharedRemindersEmptyState } from "./SharedRemindersEmptyState";
import { BusyButton } from "../../../../ui/BusyButton";

interface SharedRemindersSurfaceProps {
  readOnly?: boolean;
  state: SharedReminderSurfaceState;
}

const FALLBACK_CAPTURE_PREVIEW_CONTEXT = {
  kind: "home" as const,
  scopeId: "",
  heading: "Home",
  emptyStateLabel: ""
};
const EMPTY_TARGETS: SharedSurfaceTargetOption[] = [];

export const SharedRemindersSurface = ({ readOnly = false, state }: SharedRemindersSurfaceProps) => {
  const headingId = useId();
  const [title, setTitle] = useState("");
  const [recurrence, setRecurrence] = useState<CaptureRecurrenceDto | null>(null);
  const [remindAt, setRemindAt] = useState("");
  const [location, setLocation] = useState("");
  const [deleting, setDeleting] = useState<HomeReminderView | null>(null);
  const targets = state.kind === "available" ? (state.targets ?? EMPTY_TARGETS) : EMPTY_TARGETS;
  const defaultTargetId = state.kind === "available" ? (state.defaultTargetId ?? "") : "";
  const applyReminderPreview = useCallback((fields: { recurrence?: CaptureRecurrenceDto | null; location?: string; remindAt?: string; title?: string }) => {
    setRecurrence(fields.recurrence ?? null);
    if (fields.title) {
      setTitle(fields.title);
    }
    if (fields.remindAt) {
      setRemindAt(fields.remindAt);
    }
    if (fields.location) {
      setLocation(fields.location);
    }
  }, []);
  const preview = useIntentScopedCapturePreview({
    context: state.kind === "available" ? state.capturePreview?.context ?? FALLBACK_CAPTURE_PREVIEW_CONTEXT : FALLBACK_CAPTURE_PREVIEW_CONTEXT,
    intent: "reminder",
    onPreviewFields: applyReminderPreview,
    previewCapture: state.kind === "available" ? state.capturePreview?.previewCapture : undefined,
    defaultTargetId,
    targets
  });
  const { targetId } = preview;

  if (state.kind === "deferred") {
    return <SharedDeferredSurface copy={state.copy} title={state.title} />;
  }

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!title.trim() || !remindAt || !targetId) {
      return;
    }
    const created = await state.createReminder?.({
      targetId,
      recurrence,
      title: title.trim(),
      remindAt,
      location: location || null
    });
    if (!created) {
      return;
    }
    setTitle("");
    setRecurrence(null);
    setRemindAt("");
    setLocation("");
    preview.reset();
  };

  const deleteReminder = (reminder: HomeReminderView, onlyThisOne = false) => {
    setDeleting(null);
    void state.deleteReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id }, onlyThisOne)?.catch(() => undefined);
  };

  return (
    <section className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby={headingId}>
      <div className="flex items-center justify-between gap-sm">
        <div>
          <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
            {state.heading}
          </h2>
        </div>
        <p className="m-0 rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text-secondary" aria-label={state.summaryLabel}>
          {state.projection.activeReminders} active
        </p>
      </div>

      {!readOnly ? <form className="grid gap-sm rounded-control border border-border-muted bg-surface-low p-sm" onSubmit={handleSubmit}>
        {recurrence ? <p className="m-0 text-label-sm text-text-secondary">{recurrence.label}</p> : null}
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={`${headingId}-reminder-preview`}>
            Describe reminder
          </label>
          <input
            id={`${headingId}-reminder-preview`}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={preview.sourceText}
            aria-describedby={`${headingId}-reminder-preview-status`}
            onChange={(event) => preview.setSourceText(event.target.value)}
            placeholder="Water plants tomorrow at 9am"
          />
          <p
            id={`${headingId}-reminder-preview-status`}
            className={`m-0 text-label-sm ${preview.status === "warning" || preview.status === "unavailable" ? "text-danger" : "text-text-secondary"} ${preview.message ? "" : "sr-only"}`}
            role="status"
            aria-live="polite"
            aria-atomic="true"
          >
            {[preview.message, ...preview.warnings].filter(Boolean).join(" ")}
          </p>
        </div>
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={`${headingId}-reminder-title`}>
            New reminder
          </label>
          <input
            id={`${headingId}-reminder-title`}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder="Call the dentist"
          />
        </div>
        <div className="grid gap-sm grid-cols-2">
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Remind at
            <input
              type="datetime-local"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={remindAt}
              onChange={(event) => setRemindAt(event.target.value)}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Scope
            <select
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={targetId}
              onChange={(event) => preview.pickTarget(event.target.value)}
            >
              {targets.map((target) => (
                <option key={target.id} value={target.id}>
                  {target.label}
                </option>
              ))}
            </select>
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text col-span-2">
            Location
            <input
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={location}
              onChange={(event) => setLocation(event.target.value)}
              placeholder="Facets desktop"
            />
          </label>
        </div>
        <div className="flex items-center gap-sm">
          <BusyButton
            type="submit"
            className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text"
            disabled={!targetId}
            busy={state.isMutating ?? false}
          >
            Create reminder
          </BusyButton>
          {state.errorMessage ? (
            <p className="m-0 text-label-sm text-text-secondary" role="status">
              {state.errorMessage}
            </p>
          ) : null}
        </div>
      </form> : null}

      {state.selectedReminderStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {state.selectedReminderStatus}
        </p>
      ) : null}

      {state.projection.reminders.length === 0 ? (
        <SharedRemindersEmptyState label={state.emptyStateLabel} />
      ) : (
        <ul className="m-0 grid list-none gap-xs p-0" aria-label={state.listLabel}>
          {state.projection.reminders.map((reminder) => (
            <SharedReminderRow
              key={`${reminder.spaceId}/${reminder.id}`}
              disabled={readOnly}
              busy={state.isMutating}
              selected={state.selectedReminderId === reminder.id}
              reminder={reminder}
              onDismiss={() => void state.dismissReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id })?.catch(() => undefined)}
              onSnooze={(until) => void state.snoozeReminder?.({ spaceId: reminder.spaceId, recordId: reminder.id }, until)?.catch(() => undefined)}
              onDelete={() => (reminder.recurrenceLabel ? setDeleting(reminder) : deleteReminder(reminder))}
            />
          ))}
        </ul>
      )}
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
