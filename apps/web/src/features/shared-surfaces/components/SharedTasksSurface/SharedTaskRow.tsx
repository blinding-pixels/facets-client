import type { HomeTaskView } from "../../../../domains/task";
import { BusyButton } from "../../../../ui/BusyButton";

interface SharedTaskRowProps {
  busy?: boolean;
  disabled?: boolean;
  selected?: boolean;
  task: HomeTaskView;
  onComplete: () => void;
  onReopen: () => void;
  onDelete: () => void;
}

export const SharedTaskRow = ({ busy = false, disabled = false, selected = false, task, onComplete, onReopen, onDelete }: SharedTaskRowProps) => (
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
        <p className="m-0 text-body-sm font-semibold text-text">{task.title}</p>
        {task.recurrenceText ? <p className="m-0 text-label-sm text-text-secondary">{task.recurrenceText}</p> : null}
        <p className="m-0 text-label-sm text-text-secondary">
          {task.contextLabel}
          {task.dueLabel ? ` • ${task.dueLabel}` : ""}
        </p>
      </div>
      <div className="grid justify-items-end gap-2xs text-right">
        <p className="m-0 text-label-sm font-bold text-text-secondary">{task.statusLabel}</p>
        {task.priorityLabel ? <p className="m-0 text-label-sm text-text-secondary">{task.priorityLabel}</p> : null}
      </div>
    </div>
    <div className="mt-sm flex flex-wrap gap-xs">
      {task.isComplete ? (
        <BusyButton
          type="button"
          disabled={disabled}
          busy={busy}
          className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text"
          onClick={onReopen}
        >
          Mark incomplete
        </BusyButton>
      ) : (
        <BusyButton
          type="button"
          disabled={disabled}
          busy={busy}
          className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text"
          onClick={onComplete}
        >
          Mark complete
        </BusyButton>
      )}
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
