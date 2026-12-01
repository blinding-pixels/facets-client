import type { CaptureRecurrenceDto } from "@facets/contracts";
import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import type { FormEvent } from "react";
import { useCallback, useEffect, useId, useState } from "react";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import { useIntentScopedCapturePreview } from "../../runtime/intentScopedPreview";
import type { SharedSurfaceTargetOption, SharedTaskSurfaceState } from "../../types";
import { SharedTaskRow } from "./SharedTaskRow";
import { SharedTasksEmptyState } from "./SharedTasksEmptyState";
import { BusyButton } from "../../../../ui/BusyButton";
import type { HomeTaskView } from "../../../../domains/task";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";

interface SharedTasksSurfaceProps {
  readOnly?: boolean;
  state: SharedTaskSurfaceState;
}

const FALLBACK_CAPTURE_PREVIEW_CONTEXT = {
  kind: "home" as const,
  scopeId: "",
  heading: "Home",
  emptyStateLabel: ""
};
const EMPTY_TARGETS: SharedSurfaceTargetOption[] = [];

export const SharedTasksSurface = ({ readOnly = false, state }: SharedTasksSurfaceProps) => {
  const measurementRef = useReadMeasurementCommit(
    ["space_operational_data"],
    state.kind === "available" && state.capturePreview?.context.kind !== "home"
  );
  const headingId = useId();
  const [title, setTitle] = useState("");
  const [recurrence, setRecurrence] = useState<CaptureRecurrenceDto | null>(null);
  const [dueDate, setDueDate] = useState("");
  const [dueTime, setDueTime] = useState("");
  const [priority, setPriority] = useState<string>("");
  const [previewNotes, setPreviewNotes] = useState<string[]>([]);
  const [deleting, setDeleting] = useState<HomeTaskView | null>(null);
  const targets = state.kind === "available" ? (state.targets ?? EMPTY_TARGETS) : EMPTY_TARGETS;
  const defaultTargetId = state.kind === "available" ? (state.defaultTargetId ?? "") : "";
  const applyTaskPreview = useCallback((fields: { recurrence?: CaptureRecurrenceDto | null; assignees: string[]; dueDate?: string; dueTime?: string; priority?: string; tags: string[]; title?: string }) => {
    setRecurrence(fields.recurrence ?? null);
    if (fields.title) {
      setTitle(fields.title);
    }
    if (fields.dueDate) {
      setDueDate(fields.dueDate);
      setDueTime(fields.dueTime ?? "");
    }
    if (fields.priority) {
      setPriority(fields.priority);
    }
    setPreviewNotes([
      fields.assignees.length > 0 ? `Assignees recognized: ${fields.assignees.join(", ")}` : null,
      fields.tags.length > 0 ? `Tags recognized: ${fields.tags.join(", ")}` : null
    ].filter((note): note is string => Boolean(note)));
  }, []);
  const preview = useIntentScopedCapturePreview({
    context: state.kind === "available" ? state.capturePreview?.context ?? FALLBACK_CAPTURE_PREVIEW_CONTEXT : FALLBACK_CAPTURE_PREVIEW_CONTEXT,
    intent: "task",
    onPreviewFields: applyTaskPreview,
    previewCapture: state.kind === "available" ? state.capturePreview?.previewCapture : undefined,
    defaultTargetId,
    targets
  });
  const { targetId } = preview;

  useEffect(() => {
    if (!preview.sourceText.trim()) {
      setPreviewNotes([]);
    }
  }, [preview.sourceText]);

  if (state.kind === "deferred") {
    return <SharedDeferredSurface copy={state.copy} title={state.title} />;
  }

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!title.trim() || !targetId) {
      return;
    }
    const created = await state.createTask?.({
      targetId,
      recurrence,
      title: title.trim(),
      priority: priority || null,
      dueDate: dueDate || null,
      dueTime: dueTime || null
    });
    if (!created) {
      return;
    }
    setTitle("");
    setRecurrence(null);
    setDueDate("");
    setDueTime("");
    setPriority("");
    setPreviewNotes([]);
    preview.reset();
  };

  const deleteTask = (task: HomeTaskView, onlyThisOne = false) => {
    setDeleting(null);
    void state.deleteTask?.({ spaceId: task.spaceId, recordId: task.id }, onlyThisOne)?.catch(() => undefined);
  };

  return (
    <section ref={measurementRef} className="grid gap-md rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby={headingId}>
      <div className="flex items-center justify-between gap-sm">
        <div>
          <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
            {state.heading}
          </h2>
        </div>
        <p className="m-0 rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text-secondary" aria-label={state.summaryLabel}>
          {state.projection.openTasks} open
        </p>
      </div>

      {!readOnly ? <form className="grid gap-sm rounded-control border border-border-muted bg-surface-low p-sm" onSubmit={handleSubmit}>
        {recurrence ? <p className="m-0 text-label-sm text-text-secondary">{recurrence.label}</p> : null}
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={`${headingId}-task-preview`}>
            Describe task
          </label>
          <input
            id={`${headingId}-task-preview`}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={preview.sourceText}
            aria-describedby={`${headingId}-task-preview-status`}
            onChange={(event) => preview.setSourceText(event.target.value)}
            placeholder="Finish launch notes tomorrow at 3pm high priority"
          />
          <p
            id={`${headingId}-task-preview-status`}
            className={`m-0 text-label-sm ${preview.status === "warning" || preview.status === "unavailable" ? "text-danger" : "text-text-secondary"} ${preview.message ? "" : "sr-only"}`}
            role="status"
            aria-live="polite"
            aria-atomic="true"
          >
            {[preview.message, ...preview.warnings].filter(Boolean).join(" ")}
          </p>
          {previewNotes.length > 0 ? (
            <ul className="m-0 list-none p-0 text-label-sm text-text-secondary" aria-label="Task preview review notes">
              {previewNotes.map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
          ) : null}
        </div>
        <div className="grid gap-2xs">
          <label className="text-label-sm font-semibold text-text" htmlFor={`${headingId}-task-title`}>
            New task
          </label>
          <input
            id={`${headingId}-task-title`}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder="Draft the launch notes"
          />
        </div>
        <div className="grid gap-sm grid-cols-4">
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Due date
            <input
              type="date"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={dueDate}
              onChange={(event) => setDueDate(event.target.value)}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Time (optional)
            <input
              type="time"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={dueTime}
              onChange={(event) => setDueTime(event.target.value)}
            />
          </label>
          <label className="grid gap-2xs text-label-sm font-semibold text-text">
            Priority
            <select
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
              value={priority}
              onChange={(event) => setPriority(event.target.value)}
            >
              <option value="">None</option>
              <option value="urgent">Urgent</option>
              <option value="high">High</option>
              <option value="medium">Medium</option>
              <option value="low">Low</option>
            </select>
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
        </div>
        <div className="flex items-center gap-sm">
          <BusyButton
            type="submit"
            className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text"
            disabled={!targetId}
            busy={state.isMutating ?? false}
          >
            Create task
          </BusyButton>
          {state.errorMessage ? (
            <p className="m-0 text-label-sm text-text-secondary" role="status">
              {state.errorMessage}
            </p>
          ) : null}
        </div>
      </form> : null}

      {state.selectedTaskStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {state.selectedTaskStatus}
        </p>
      ) : null}

      {state.projection.tasks.length === 0 ? (
        <SharedTasksEmptyState label={state.emptyStateLabel} />
      ) : (
        <ul className="m-0 grid list-none gap-xs p-0" aria-label={state.listLabel}>
          {state.projection.tasks.map((task) => (
            <SharedTaskRow
              key={`${task.spaceId}/${task.id}`}
              disabled={readOnly}
              busy={state.isMutating}
              selected={state.selectedTaskId === task.id}
              task={task}
              onComplete={() => void state.completeTask?.({ spaceId: task.spaceId, recordId: task.id })?.catch(() => undefined)}
              onReopen={() => void state.reopenTask?.({ spaceId: task.spaceId, recordId: task.id })?.catch(() => undefined)}
              onDelete={() => (task.recurrenceText ? setDeleting(task) : deleteTask(task))}
            />
          ))}
        </ul>
      )}
      {deleting ? (
        <RepeatDeleteDialog
          kind="task"
          title={deleting.title}
          repeats={deleting.recurrenceText}
          onCancel={() => setDeleting(null)}
          onDelete={(onlyThisOne) => deleteTask(deleting, onlyThisOne)}
        />
      ) : null}
    </section>
  );
};
