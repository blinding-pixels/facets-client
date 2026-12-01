import type { ReactNode } from "react";
import { DAILY_BRIEF_MOVE_HELP_ID, briefItemDomId, type DailyBriefDrag, type DailyBriefMovable } from "./dailyBriefMove";

interface DailyBriefMovableRowProps {
  item: DailyBriefMovable;
  label: string;
  className: string;
  drag: DailyBriefDrag;
  onPickUp: (item: DailyBriefMovable) => void;
  children: ReactNode;
}

export const DailyBriefMovableRow = ({ item, label, className, drag, onPickUp, children }: DailyBriefMovableRowProps) => (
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
  >
    {children}
  </button>
);
