import { useEffect, useRef, useState, type DragEvent, type RefObject } from "react";
import { formatDisplayTime } from "../../../../domains/date-time";
import type { HomeDailyBriefTimelineItem } from "../../../../domains/home-dashboard";
import type { HomeDailyBriefDay } from "../../types";
import { dailyBriefWhen, type DailyBriefRowActions } from "./DailyBriefItemActions";
import { DailyBriefItemTitle, DailyBriefMovableRow, DailyBriefOpenRow } from "./DailyBriefMovableRow";
import { DAILY_BRIEF_DRAG_TYPE, atShare, dayShare, isMovable, type DailyBriefDrag, type DailyBriefMovable, type DailyBriefMove } from "./dailyBriefMove";

interface DailyBriefTimelineListProps {
  items: HomeDailyBriefTimelineItem[];
  day: HomeDailyBriefDay | null;
  move: DailyBriefMove | null;
  headingRef: RefObject<HTMLHeadingElement | null>;
  drag: DailyBriefDrag;
  onPickUp: (item: DailyBriefMovable) => void;
  actions: DailyBriefRowActions;
  onStep: (minutes: number) => void;
  onPlace: () => void;
  onCancel: () => void;
  onLeave: () => void;
  onDropAt: (atMs: number, id: string) => void;
}

const ROW = "grid grid-cols-[7rem_minmax(0,1fr)_6rem] items-center gap-sm rounded-control px-sm py-xs";
const SIX_HOURS_MS = 6 * 60 * 60_000;

export const DailyBriefTimelineList = ({
  items,
  day,
  move,
  headingRef,
  drag,
  onPickUp,
  actions,
  onStep,
  onPlace,
  onCancel,
  onLeave,
  onDropAt
}: DailyBriefTimelineListProps) => {
  const marker = useRef<HTMLButtonElement | null>(null);
  const [hoverMs, setHoverMs] = useState<number | null>(null);
  const moving = move !== null;
  useEffect(() => {
    if (moving) marker.current?.focus();
  }, [moving]);

  const dropMs = (event: DragEvent, shownDay: HomeDailyBriefDay): number => {
    const box = event.currentTarget.getBoundingClientRect();
    return atShare(shownDay, (event.clientX - box.left) / box.width);
  };
  const left = (shownDay: HomeDailyBriefDay, ms: number) => ({ left: `${dayShare(shownDay, ms) * 100}%` });

  return (
    <section className="grid gap-xs" aria-labelledby="daily-brief-timeline-heading">
      <h3 id="daily-brief-timeline-heading" ref={headingRef} tabIndex={-1} className="m-0 text-body-sm focus:outline-none">
        Today timeline
      </h3>
      {day ? (
        <div
          aria-hidden="true"
          data-daily-brief-track=""
          className="relative h-12 rounded-control border border-border-muted bg-surface"
          onDragOver={(event) => {
            if (!event.dataTransfer.types.includes(DAILY_BRIEF_DRAG_TYPE)) return;
            event.preventDefault();
            event.dataTransfer.dropEffect = "move";
            setHoverMs(dropMs(event, day));
          }}
          onDragLeave={() => setHoverMs(null)}
          onDrop={(event) => {
            if (!event.dataTransfer.types.includes(DAILY_BRIEF_DRAG_TYPE)) return;
            event.preventDefault();
            setHoverMs(null);
            onDropAt(dropMs(event, day), event.dataTransfer.getData(DAILY_BRIEF_DRAG_TYPE));
          }}
        >
          {[0, 1, 2, 3].map((quarter) => {
            const ms = Date.parse(day.startsAt) + quarter * SIX_HOURS_MS;
            return (
              <span key={quarter} className="absolute bottom-0 pl-2xs text-label-sm text-text-secondary" style={left(day, ms)}>
                {formatDisplayTime(new Date(ms))}
              </span>
            );
          })}
          {items.filter((item) => !item.allDay).map((item) => (
            <span
              key={item.id}
              title={item.title}
              draggable={isMovable(item)}
              onDragStart={(event) => isMovable(item) && drag.onDragStart(event, item)}
              onDragEnd={drag.onDragEnd}
              className="absolute top-xs size-3 -translate-x-1/2 rounded-full bg-primary"
              style={left(day, Date.parse(item.timeIso))}
            />
          ))}
          {[move?.atMs, hoverMs].map((ms, index) =>
            ms == null ? null : (
              <span key={index} className="pointer-events-none absolute inset-y-0 w-0.5 bg-text" style={left(day, ms)} />
            )
          )}
        </div>
      ) : null}
      {move ? (
        <button
          ref={marker}
          type="button"
          aria-describedby="daily-brief-place-help"
          className="justify-self-start rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={onPlace}
          onBlur={onLeave}
          onKeyDown={(event) => {
            if (event.code === "Period" || event.code === "Comma") {
              event.preventDefault();
              onStep((event.code === "Period" ? 1 : -1) * (event.shiftKey ? 5 : 15));
            } else if (event.key === "Escape") {
              event.preventDefault();
              onCancel();
            }
          }}
        >
          Moving {move.item.title}, {formatDisplayTime(new Date(move.atMs))}
        </button>
      ) : null}
      <p id="daily-brief-place-help" className="sr-only">
        Period moves it 15 minutes later and comma 15 minutes earlier; with Shift, 5 minutes. Enter places it, Escape leaves it where it was.
      </p>
      {items.length > 0 ? (
        <ol className="m-0 grid gap-xs p-0" aria-label="Active Daily Brief items">
          {items.map((item) => {
            const when = dailyBriefWhen(item);
            const row = (
              <>
                <time className="text-label-sm text-text-secondary" dateTime={item.timeIso}>
                  {when}
                </time>
                <DailyBriefItemTitle title={item.title} spaceName={item.spaceName} />
                <span className="justify-self-end text-label-sm text-text-secondary">{itemLabel(item.type)}</span>
              </>
            );
            const label = [item.title, item.spaceName, when, itemLabel(item.type)].filter(Boolean).join(", ");
            return (
              <li key={item.id} className="relative rounded-control border border-border-muted bg-surface">
                {day && isMovable(item) ? (
                  <DailyBriefMovableRow item={item} label={label} className={ROW} drag={drag} onPickUp={onPickUp} actions={actions}>
                    {row}
                  </DailyBriefMovableRow>
                ) : (
                  <DailyBriefOpenRow item={item} label={label} className={ROW} actions={actions}>
                    {row}
                  </DailyBriefOpenRow>
                )}
                {actions.menu(item)}
              </li>
            );
          })}
        </ol>
      ) : (
        <p className="m-0 rounded-control border border-border-muted bg-surface px-sm py-xs text-text-secondary">
          No visible timeline items.
        </p>
      )}
    </section>
  );
};

const itemLabel = (type: HomeDailyBriefTimelineItem["type"]): string => {
  if (type === "calendar") {
    return "Event";
  }
  if (type === "tasks") {
    return "Task";
  }
  return "Reminder";
};
