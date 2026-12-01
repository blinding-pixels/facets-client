import type { CaptureRecurrenceDto } from "@facets/contracts";
import type { FormEvent } from "react";
import { useCallback, useId, useState } from "react";
import { CalendarView } from "../../../calendar";
import { useIntentScopedCapturePreview } from "../../runtime/intentScopedPreview";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import type { SharedSurfaceRuntime } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";

interface SharedCalendarSurfaceProps {
  readOnly?: boolean;
  runtime: SharedSurfaceRuntime;
}

export const SharedCalendarSurface = ({ readOnly = false, runtime }: SharedCalendarSurfaceProps) => {
  const previewInputId = useId();
  const previewStatusId = useId();
  const [title, setTitle] = useState("");
  const [recurrence, setRecurrence] = useState<CaptureRecurrenceDto | null>(null);
  const [allDay, setAllDay] = useState(false);
  const [startAt, setStartAt] = useState("");
  const [endAt, setEndAt] = useState("");
  const [alertAt, setAlertAt] = useState("");
  const [location, setLocation] = useState("");
  const selectedEvents = runtime.calendarRuntime.projection?.selectedDay.events ?? [];
  const [deleting, setDeleting] = useState<(typeof selectedEvents)[number] | null>(null);
  const deleteEvent = (event: (typeof selectedEvents)[number], occurrence: string | null = null) => {
    setDeleting(null);
    void runtime.calendarMutations.deleteEvent(event, occurrence).catch(() => undefined);
  };
  const applyCalendarPreview = useCallback(
    (fields: { recurrence?: CaptureRecurrenceDto | null; allDay?: boolean; alertAt?: string; endAt?: string; location?: string; startAt?: string; title?: string }) => {
      setRecurrence(fields.recurrence ?? null);
      if (fields.title) {
        setTitle(fields.title);
      }
      if (fields.startAt) {
        setAllDay(Boolean(fields.allDay));
        setStartAt(fields.startAt);
        setEndAt(fields.endAt ?? "");
      }
      if (fields.endAt) {
        setEndAt(fields.endAt);
      }
      if (fields.alertAt) {
        setAlertAt(fields.alertAt);
      }
      if (fields.location) {
        setLocation(fields.location);
      }
    },
    []
  );
  const preview = useIntentScopedCapturePreview({
    context: runtime.capturePreview.context,
    intent: "calendar",
    onPreviewFields: applyCalendarPreview,
    previewCapture: runtime.capturePreview.previewCapture,
    defaultTargetId: runtime.calendarMutations.defaultTargetId,
    targets: runtime.calendarMutations.targets
  });
  const { targetId } = preview;

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!title.trim() || !startAt || !targetId) {
      return;
    }
    const created = await runtime.calendarMutations.createEvent({
      targetId,
      recurrence,
      title: title.trim(),
      allDay,
      startAt,
      endAt: endAt || null,
      timezone:
        typeof Intl !== "undefined" ? Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC" : "UTC",
      location: location || null,
      alertAt: alertAt || null
    });
    if (!created) {
      return;
    }
    setTitle("");
    setRecurrence(null);
    setAllDay(false);
    setStartAt("");
    setEndAt("");
    setAlertAt("");
    setLocation("");
    preview.reset();
  };

  if (runtime.calendarUnread) {
    return <SharedDeferredSurface title={runtime.calendarUnread.title} copy={runtime.calendarUnread.copy} />;
  }

  return (
    <div className="grid gap-md">
      {!readOnly ? <form className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" onSubmit={handleSubmit}>
        {recurrence ? <p className="m-0 text-label-sm text-text-secondary">{recurrence.label}</p> : null}
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={previewInputId}>
            Describe event
          </label>
          <input
            id={previewInputId}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={preview.sourceText}
            aria-describedby={previewStatusId}
            onChange={(currentEvent) => preview.setSourceText(currentEvent.target.value)}
            placeholder="Team check-in tomorrow 3pm to 4pm"
          />
          <p
            id={previewStatusId}
            className={`m-0 text-label-sm ${preview.status === "warning" || preview.status === "unavailable" ? "text-danger" : "text-text-secondary"} ${preview.message ? "" : "sr-only"}`}
            role="status"
            aria-live="polite"
            aria-atomic="true"
          >
            {[preview.message, ...preview.warnings].filter(Boolean).join(" ")}
          </p>
        </div>
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={`calendar-${runtime.context.scopeId}-title`}>
            New event
          </label>
          <input
            id={`calendar-${runtime.context.scopeId}-title`}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={title}
            onChange={(currentEvent) => setTitle(currentEvent.target.value)}
            placeholder="Shared-surface architecture review"
          />
        </div>
        <label className="flex items-center gap-xs text-label-sm font-semibold text-text">
          <input
            type="checkbox"
            checked={allDay}
            onChange={(currentEvent) => {
              setAllDay(currentEvent.target.checked);
              setStartAt("");
              setEndAt("");
            }}
          />
          All day
        </label>
        <div className="grid gap-sm grid-cols-2">
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Start
            <input
              type={allDay ? "date" : "datetime-local"}
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={startAt}
              onChange={(currentEvent) => {
                const moved = currentEvent.target.value;
                setStartAt(moved);
                if (endAt && startAt && moved) {
                  void runtime.calendarMutations
                    .endAfterStartMoves(startAt, endAt, moved)
                    .then((next) => setEndAt((current) => (current === endAt ? next : current)), () => undefined);
                }
              }}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            End
            <input
              type={allDay ? "date" : "datetime-local"}
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={endAt}
              onChange={(currentEvent) => setEndAt(currentEvent.target.value)}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Alert
            <input
              type="datetime-local"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={alertAt}
              onChange={(currentEvent) => setAlertAt(currentEvent.target.value)}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Scope
            <select
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={targetId}
              onChange={(currentEvent) => preview.pickTarget(currentEvent.target.value)}
            >
              {runtime.calendarMutations.targets.map((target) => (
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
              onChange={(currentEvent) => setLocation(currentEvent.target.value)}
              placeholder="Facets desktop"
            />
          </label>
        </div>
        <div className="flex items-center gap-sm">
          <BusyButton
            type="submit"
            className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text"
            disabled={!targetId}
            busy={runtime.calendarMutations.isMutating}
          >
            Create event
          </BusyButton>
          {runtime.calendarMutations.errorMessage ? (
            <p className="m-0 text-label-sm text-text-secondary" role="status">
              {runtime.calendarMutations.errorMessage}
            </p>
          ) : null}
        </div>
      </form> : null}
      <CalendarView runtime={runtime.calendarRuntime} />
      {runtime.calendarMutations.selectedEventStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {runtime.calendarMutations.selectedEventStatus}
        </p>
      ) : null}
      {!readOnly && selectedEvents.length > 0 ? (
        <section className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle">
          <h3 className="m-0 font-serif text-heading-4 tracking-heading">Delete events</h3>
          <ul className="m-0 grid list-none gap-xs p-0">
            {selectedEvents.map((event) => (
              <li key={event.id} className="flex items-center justify-between gap-sm rounded-control border border-border-muted bg-surface-highest px-sm py-sm">
                <div className="grid gap-2xs">
                  <p className="m-0 text-body-sm font-semibold text-text">{event.title}</p>
                  {event.recurrenceText ? <p className="m-0 text-label-sm text-text-secondary">{event.recurrenceText}</p> : null}
                  <p className="m-0 text-label-sm text-text-secondary">{event.timeLabel || "Time not set"}</p>
                </div>
                <BusyButton
                  type="button"
                  className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text-secondary"
                  busy={runtime.calendarMutations.isMutating}
                  onClick={() => (event.occurrence ? setDeleting(event) : deleteEvent(event))}
                >
                  Delete
                </BusyButton>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {deleting ? (
        <RepeatDeleteDialog
          kind="event"
          title={deleting.title}
          repeats={deleting.recurrenceText}
          onCancel={() => setDeleting(null)}
          onDelete={(onlyThisOne) => deleteEvent(deleting, onlyThisOne ? deleting.occurrence : null)}
        />
      ) : null}
    </div>
  );
};
