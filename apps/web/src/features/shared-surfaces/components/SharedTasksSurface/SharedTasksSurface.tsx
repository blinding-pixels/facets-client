import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import { useState } from "react";
import { SharedDeferredSurface } from "../SharedDeferredSurface";
import type { SharedTaskSurfaceState } from "../../types";
import { SharedTaskRow } from "./SharedTaskRow";
import { SharedTasksEmptyState } from "./SharedTasksEmptyState";
import type { HomeTaskView } from "../../../../domains/task";
import { RepeatDeleteDialog } from "../RepeatDeleteDialog/RepeatDeleteDialog";
import { SurfaceTopRow, useDeleteWithUndo } from "../SurfaceList/SurfaceList";

interface SharedTasksSurfaceProps {
  readOnly?: boolean;
  state: SharedTaskSurfaceState;
}

const taskKey = (task: HomeTaskView) => `${task.spaceId}/${task.id}`;

export const SharedTasksSurface = ({ readOnly = false, state }: SharedTasksSurfaceProps) => {
  const measurementRef = useReadMeasurementCommit(["space_operational_data"], state.kind === "available" && state.contextKind !== "home");
  const [showDone, setShowDone] = useState(false);
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const [deleting, setDeleting] = useState<HomeTaskView | null>(null);
  const undo = useDeleteWithUndo();

  if (state.kind === "deferred") {
    return <SharedDeferredSurface copy={state.copy} title={state.title} />;
  }

  const deleteTask = (task: HomeTaskView, onlyThisOne = false) => {
    setDeleting(null);
    undo.remove({
      key: taskKey(task),
      title: task.title,
      commit: () => void state.deleteTask?.({ spaceId: task.spaceId, recordId: task.id }, onlyThisOne)?.catch(() => undefined)
    });
  };
  const shown = state.projection.tasks.filter(
    (task) => taskKey(task) !== undo.deletingKey && (showDone || !task.isComplete || ticked.has(taskKey(task)))
  );
  const row = (task: HomeTaskView) => (
    <SharedTaskRow
      key={taskKey(task)}
      busy={state.isMutating}
      disabled={readOnly}
      selected={state.selectedTaskId === task.id}
      task={task}
      onComplete={() => {
        setTicked((current) => new Set(current).add(taskKey(task)));
        void state.completeTask?.({ spaceId: task.spaceId, recordId: task.id })?.catch(() => undefined);
      }}
      onReopen={() => void state.reopenTask?.({ spaceId: task.spaceId, recordId: task.id })?.catch(() => undefined)}
      onDelete={() => (task.recurrenceText ? setDeleting(task) : deleteTask(task))}
      onAssign={
        state.assignTask
          ? (assigneeMemberIds) => void state.assignTask?.({ spaceId: task.spaceId, recordId: task.id }, assigneeMemberIds)?.catch(() => undefined)
          : undefined
      }
    />
  );

  return (
    <section ref={measurementRef} className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle">
      <SurfaceTopRow
        add={readOnly ? null : "task"}
        count={`${state.projection.openTasks} open`}
        showDone={showDone}
        onShowDone={setShowDone}
        scope={state.projection.scope}
        onScope={state.setScope}
      />
      {state.errorMessage || state.selectedTaskStatus ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          {state.errorMessage ?? state.selectedTaskStatus}
        </p>
      ) : null}
      {shown.length === 0 ? (
        <SharedTasksEmptyState label={state.emptyStateLabel} />
      ) : (
        <ul className="m-0 grid list-none gap-2xs p-0" aria-label={state.listLabel}>
          {shown.map(row)}
        </ul>
      )}
      {undo.slip}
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
