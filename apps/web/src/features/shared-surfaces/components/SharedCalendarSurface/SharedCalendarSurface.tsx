import { useState } from "react";
import { CalendarView } from "../../../calendar";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import type { SharedSurfaceRuntime } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";
import { SurfaceTopRow, useDeleteWithUndo } from "../SurfaceList/SurfaceList";
import { AssigneePicker } from "../AssigneePicker";

interface SharedCalendarSurfaceProps {
  readOnly?: boolean;
  runtime: SharedSurfaceRuntime;
}

export const SharedCalendarSurface = ({ readOnly = false, runtime }: SharedCalendarSurfaceProps) => {
  const selectedEvents = runtime.calendarRuntime.projection?.selectedDay.events ?? [];
  const [deleting, setDeleting] = useState<(typeof selectedEvents)[number] | null>(null);
  const undo = useDeleteWithUndo();
  const deleteEvent = (event: (typeof selectedEvents)[number], occurrence: string | null = null) => {
    setDeleting(null);
    undo.remove({
      key: `${event.id}/${occurrence ?? ""}`,
      title: event.title,
      commit: () => void runtime.calendarMutations.deleteEvent(event, occurrence).catch(() => undefined)
    });
  };
  const shownEvents = selectedEvents.filter(
    (event) => undo.deletingKey !== `${event.id}/` && undo.deletingKey !== `${event.id}/${event.occurrence ?? ""}`
  );
  const { projection } = runtime.calendarRuntime;
  const calendarRuntime = projection
    ? { ...runtime.calendarRuntime, projection: { ...projection, selectedDay: { ...projection.selectedDay, events: shownEvents } } }
    : runtime.calendarRuntime;

  if (runtime.calendarUnread) {
    return <SharedDeferredSurface title={runtime.calendarUnread.title} copy={runtime.calendarUnread.copy} />;
  }

  return (
    <div className="grid gap-md">
      <CalendarView runtime={calendarRuntime}>
        <SurfaceTopRow add={readOnly ? null : "calendar-event"} scope={runtime.scope} onScope={runtime.setScope} />
      </CalendarView>
      {runtime.calendarMutations.errorMessage || runtime.calendarMutations.selectedEventStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {runtime.calendarMutations.errorMessage ?? runtime.calendarMutations.selectedEventStatus}
        </p>
      ) : null}
      {!readOnly && shownEvents.length > 0 ? (
        <section className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle">
          <h2 className="m-0 font-serif text-heading-4 tracking-heading">Change events</h2>
          <ul className="m-0 grid list-none gap-xs p-0">
            {shownEvents.map((event) => (
              <li key={event.id} className="flex items-center justify-between gap-sm rounded-control border border-border-muted bg-surface-highest px-sm py-sm">
                <div className="grid gap-2xs">
                  <p className="m-0 text-body-sm font-semibold text-text">{event.title}</p>
                  {event.recurrenceText ? <p className="m-0 text-label-sm text-text-secondary">{event.recurrenceText}</p> : null}
                  <p className="m-0 text-label-sm text-text-secondary">{event.timeLabel || "Time not set"}</p>
                </div>
                {event.spaceId ? (
                  <AssigneePicker
                    spaceId={event.spaceId}
                    assignees={event.assignees}
                    busy={runtime.calendarMutations.isMutating}
                    onAssign={(assigneeMemberIds) => void runtime.calendarMutations.assignEvent(event, assigneeMemberIds).catch(() => undefined)}
                  />
                ) : null}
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
      {undo.slip}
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
