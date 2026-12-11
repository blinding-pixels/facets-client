import type { ReactNode } from "react";
import type { DailyBriefItem, DailyBriefRowActions } from "./DailyBriefItemActions";
import { DAILY_BRIEF_MOVE_HELP_ID, briefItemDomId, type DailyBriefDrag, type DailyBriefMovable } from "./dailyBriefMove";

interface DailyBriefMovableRowProps {
  item: DailyBriefMovable;
  label: string;
  className: string;
  drag: DailyBriefDrag;
  onPickUp: (item: DailyBriefMovable) => void;
  actions: DailyBriefRowActions;
  children: ReactNode;
}

export const DailyBriefMovableRow = ({ item, label, className, drag, onPickUp, actions, children }: DailyBriefMovableRowProps) => (
  <button
    id={briefItemDomId(item.id)}
    type="button"
    draggable
    aria-label={label}
    aria-describedby={DAILY_BRIEF_MOVE_HELP_ID}
    className={`${className} w-full cursor-grab text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring`}
    onClick={() => onPickUp(item)}
    onDragStart={(event) => drag.onDragStart(event, item)}
    onDragEnd={drag.onDragEnd}
    {...actions.rowProps(item)}
  >
    {children}
  </button>
);

export const DailyBriefOpenRow = ({ item, label, className, actions, children }: Omit<DailyBriefMovableRowProps, "item" | "drag" | "onPickUp"> & { item: DailyBriefItem }) => (
  <button
    id={briefItemDomId(item.id)}
    type="button"
    aria-label={label}
    className={`${className} w-full text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring`}
    onClick={() => actions.quickView(item)}
    {...actions.rowProps(item)}
  >
    {children}
  </button>
);

export const DailyBriefItemTitle = ({ title, spaceName }: { title: string; spaceName?: string | null }) => (
  <span className="grid min-w-0">
    <span className="truncate font-bold">{title}</span>
    {spaceName ? <span className="truncate text-label-sm text-text-secondary">{spaceName}</span> : null}
  </span>
);
