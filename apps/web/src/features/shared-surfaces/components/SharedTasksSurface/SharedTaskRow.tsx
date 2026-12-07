import { useId, useState } from "react";
import type { HomeTaskView } from "../../../../domains/task";
import { AssigneePicker } from "../AssigneePicker";

interface SharedTaskRowProps {
  busy?: boolean;
  disabled?: boolean;
  selected?: boolean;
  task: HomeTaskView;
  onComplete: () => void;
  onReopen: () => void;
  onDelete: () => void;
  onAssign?: (assigneeMemberIds: string[]) => void;
}

const PRIORITY_EDGE: Record<NonNullable<HomeTaskView["priority"]> | "none", string> = {
  urgent: "border-l-danger",
  high: "border-l-priority-high",
  medium: "border-l-priority-medium",
  low: "border-l-priority-low",
  none: "border-l-transparent"
};

export const SharedTaskRow = ({
  busy = false,
  disabled = false,
  selected = false,
  task,
  onComplete,
  onReopen,
  onDelete,
  onAssign
}: SharedTaskRowProps) => {
  const [open, setOpen] = useState(selected);
  const detailsId = useId();
  const details = [
    ["In", task.contextLabel],
    ["Repeats", task.recurrenceText],
    ["State", task.statusLabel],
    ["Priority", task.priorityLabel]
  ].filter((entry): entry is [string, string] => Boolean(entry[1]));
  return (
    <li
      aria-current={selected ? "true" : undefined}
      className={`rounded-control border-l-4 ${PRIORITY_EDGE[task.priority ?? "none"]} ${selected ? "selected-ribbon" : "bg-surface-highest"}`}
    >
      <div className="flex items-center gap-sm px-sm py-xs">
        <span className="relative grid shrink-0 place-items-center">
          <input
            type="checkbox"
            className="peer size-[1.125rem] cursor-pointer appearance-none rounded-full border-2 border-border-primary transition-[background-color,transform] duration-150 checked:scale-110 checked:border-primary checked:bg-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-default"
            aria-label={`Complete ${task.title}`}
            checked={task.isComplete}
            disabled={disabled}
            onChange={task.isComplete ? onReopen : onComplete}
          />
          <svg aria-hidden="true" viewBox="0 0 12 12" className="pointer-events-none absolute size-[0.625rem] text-on-primary opacity-0 transition-opacity duration-150 peer-checked:opacity-100">
            <path d="M2 6.5 5 9l5-6" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </span>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={detailsId}
          className="flex min-w-0 flex-1 items-baseline justify-between gap-sm rounded-control text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={() => setOpen((current) => !current)}
        >
          <span className={`truncate text-body-sm font-semibold ${task.isComplete ? "text-text-secondary line-through" : "text-text"}`}>
            {task.title}
          </span>
          {task.dueLabel ? <span className="shrink-0 text-label-sm text-text-secondary">{task.dueLabel}</span> : null}
        </button>
      </div>
      <div id={detailsId} hidden={!open} className="grid gap-xs px-sm pb-sm pl-[calc(var(--space-sm)*2+1.125rem)]">
        <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-sm gap-y-2xs text-label-sm">
          {details.map(([term, value]) => (
            <div key={term} className="contents">
              <dt className="text-text-secondary">{term}</dt>
              <dd className="m-0 text-text">{value}</dd>
            </div>
          ))}
        </dl>
        {onAssign && task.spaceId ? (
          <AssigneePicker spaceId={task.spaceId} assignees={task.assignees} disabled={disabled} busy={busy} onAssign={onAssign} />
        ) : null}
        {disabled ? null : (
          <button
            type="button"
            className="justify-self-start rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            onClick={onDelete}
          >
            Delete
          </button>
        )}
      </div>
    </li>
  );
};
