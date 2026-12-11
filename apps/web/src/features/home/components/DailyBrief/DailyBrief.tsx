import { useMemo, useRef, useState } from "react";
import { formatDisplayTime } from "../../../../domains/date-time";
import { useLiveAnnouncer } from "../../../../ui/LiveAnnouncer";
import {
  applyDailyBriefTypeFilters,
  createDefaultDailyBriefTypeFilters,
  type HomeDailyBriefProjection,
  type HomeDailyBriefTypeFilterId
} from "../../../../domains/home-dashboard";
import type { SharedReminderSurfaceState, SharedSurfaceItemChange, SharedSurfaceItemRef } from "../../../shared-surfaces";
import { useDailyBriefItemActions } from "./DailyBriefItemActions";
import type { HomeDailyBriefViewModel, HomeOperationalSurfaceStatus } from "../../types";
import { DailyBriefBacklogList } from "./DailyBriefBacklogList";
import { DailyBriefHeader } from "./DailyBriefHeader";
import { DailyBriefIncompleteRead, DailyBriefSurfaceState } from "./DailyBriefSurfaceState";
import { DailyBriefTimelineList } from "./DailyBriefTimelineList";
import { DailyBriefTotals } from "./DailyBriefTotals";
import { DailyBriefTrueZeroState } from "./DailyBriefTrueZeroState";
import { DailyBriefTypeFilters } from "./DailyBriefTypeFilters";
import { DAILY_BRIEF_DRAG_TYPE, DAILY_BRIEF_MOVE_HELP_ID, MINUTE_MS, briefItemDomId, onDay, type DailyBriefDrag, type DailyBriefMovable, type DailyBriefMove } from "./dailyBriefMove";

interface DailyBriefProps {
  surfaceStatus: HomeOperationalSurfaceStatus;
  viewModel: HomeDailyBriefViewModel;
  reminders?: SharedReminderSurfaceState;
  changeItem: (item: SharedSurfaceItemRef, change: SharedSurfaceItemChange) => Promise<boolean>;
  onOpenItem: (item: SharedSurfaceItemRef) => void;
}

export const DailyBrief = ({ surfaceStatus, viewModel, reminders, changeItem, onOpenItem }: DailyBriefProps) => {
  const [filters, setFilters] = useState(createDefaultDailyBriefTypeFilters);
  const [move, setMove] = useState<DailyBriefMove | null>(null);
  const dragged = useRef<DailyBriefMovable | null>(null);
  const timelineHeading = useRef<HTMLHeadingElement | null>(null);
  const { announceAssertive } = useLiveAnnouncer();
  const { day } = viewModel;
  const projection = useMemo(
    () => applyDailyBriefTypeFilters(viewModel.projection, filters, viewModel.referenceDate),
    [filters, viewModel.projection, viewModel.referenceDate]
  );

  const toggleFilter = (filterId: HomeDailyBriefTypeFilterId) => {
    setFilters((current) => ({ ...current, [filterId]: !current[filterId] }));
  };

  const pickUp = (item: DailyBriefMovable) => {
    if (day) {
      setMove({ item, atMs: "reason" in item ? onDay(day, Date.now() + 7.5 * MINUTE_MS, 15) : Date.parse(item.timeIso) });
    }
  };

  const place = async (item: DailyBriefMovable, atMs: number) => {
    setMove(null);
    if (("reason" in item || atMs !== Date.parse(item.timeIso)) && (await changeItem(item, { kind: "move", at: new Date(atMs).toISOString() }))) {
      announceAssertive(`${item.title} moved to ${formatDisplayTime(new Date(atMs))}.`);
    }
  };

  const cancel = () => {
    if (!move) return;
    setMove(null);
    document.getElementById(briefItemDomId(move.item.id))?.focus();
    announceAssertive(`${move.item.title} stays where it was.`);
  };

  const { actions, dialogs } = useDailyBriefItemActions({ canMove: day !== null, changeItem, onOpenItem, onPickUp: pickUp });

  const dragProps: DailyBriefDrag = {
    onDragStart: (event, item) => {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData(DAILY_BRIEF_DRAG_TYPE, item.id);
      dragged.current = item;
    },
    onDragEnd: () => (dragged.current = null)
  };

  if (surfaceStatus.state !== "ready") {
    const failed = surfaceStatus.state === "failed";
    return (
      <section
        className="grid gap-sm rounded-panel border border-border-muted bg-surface-container p-md"
        aria-labelledby="daily-brief-heading"
        data-daily-brief-state={surfaceStatus.state}
      >
        <p className="sr-only" role="status" aria-live="polite">
          {failed
            ? "Daily Brief couldn't read Calendar, Tasks, and Reminders."
            : "Daily Brief is reading Calendar, Tasks, and Reminders."}
        </p>
        <div className="grid grid-cols-[minmax(12rem,1fr)_minmax(18rem,2fr)_minmax(12rem,1fr)] items-start gap-md">
          <DailyBriefHeader viewModel={viewModel} />
          {failed ? (
            <DailyBriefSurfaceState
              title="Calendar, Tasks, and Reminders couldn't be read."
              detail="Daily Brief can't show what needs attention until Facets reads your Spaces."
              onRetry={surfaceStatus.retry}
            />
          ) : (
            <DailyBriefSurfaceState
              title="Reading your Spaces."
              detail="Calendar, Tasks, and Reminders appear here once Facets has read them."
            />
          )}
        </div>
      </section>
    );
  }

  const { readingSpaceNames, retry, unreadableSpaceNames } = surfaceStatus;
  const missingSpaceCount = readingSpaceNames.length + unreadableSpaceNames.length;
  const statusText = dailyBriefStatusText(projection, missingSpaceCount);

  return (
    <section
      className="grid gap-sm rounded-panel border border-border-muted bg-surface-container p-md"
      aria-labelledby="daily-brief-heading"
      data-daily-brief-state={projection.state}
    >
      <p className="sr-only" role="status" aria-live="polite">
        {statusText}
      </p>
      <p id={DAILY_BRIEF_MOVE_HELP_ID} className="sr-only">
        Space picks it up to move it on today's timeline. Shift F10 opens its actions.
      </p>
      <div className="grid grid-cols-[minmax(12rem,1fr)_minmax(18rem,2fr)_minmax(12rem,1fr)] items-start gap-md">
        <DailyBriefHeader viewModel={viewModel} />
        <div className="grid gap-sm">
          {projection.state === "true-zero" && missingSpaceCount > 0 ? (
            <DailyBriefSurfaceState
              title="Nothing due in the Spaces Facets has read."
              detail="Some Spaces aren't included yet, so this isn't the full picture."
            />
          ) : projection.state === "true-zero" ? (
            <DailyBriefTrueZeroState />
          ) : (
            <DailyBriefTimelineList
              items={projection.state === "active-day" ? projection.timelineItems : []}
              day={day}
              move={move}
              headingRef={timelineHeading}
              drag={dragProps}
              onPickUp={pickUp}
              actions={actions}
              onStep={(minutes) => {
                if (!move || !day) return;
                const atMs = onDay(day, move.atMs + minutes * MINUTE_MS);
                setMove({ ...move, atMs });
                announceAssertive(formatDisplayTime(new Date(atMs)));
              }}
              onPlace={() => {
                timelineHeading.current?.focus();
                if (move) void place(move.item, move.atMs);
              }}
              onCancel={cancel}
              onLeave={() => setMove(null)}
              onDropAt={(atMs, id) => {
                const item = dragged.current;
                if (item?.id === id) void place(item, atMs);
              }}
            />
          )}
          {missingSpaceCount > 0 ? (
            <DailyBriefIncompleteRead
              onRetry={retry}
              readingSpaceNames={readingSpaceNames}
              unreadableSpaceNames={unreadableSpaceNames}
            />
          ) : null}
        </div>
        <div className="grid justify-items-end gap-xs">
          <DailyBriefTotals projection={projection} />
          <DailyBriefTypeFilters filters={filters} onToggleFilter={toggleFilter} />
        </div>
      </div>
      {projection.state !== "true-zero" ? (
        <DailyBriefBacklogList
          items={projection.backlogItems}
          reminders={reminders}
          canMove={day !== null}
          drag={dragProps}
          onPickUp={pickUp}
          actions={actions}
        />
      ) : null}
      {dialogs}
    </section>
  );
};

const dailyBriefStatusText = (projection: HomeDailyBriefProjection, missingSpaceCount: number): string => {
  const unreadablePhrase =
    missingSpaceCount === 0 ? "" : ` ${countPhrase(missingSpaceCount, "Space")} not included.`;

  if (projection.state === "true-zero") {
    return missingSpaceCount === 0
      ? "Daily Brief is clear for the active window."
      : `Daily Brief has nothing due in the Spaces Facets has read.${unreadablePhrase}`;
  }

  const timelinePhrase = countPhrase(projection.timelineItems.length, "timeline item");
  const backlogPhrase = countPhrase(projection.backlogItems.length, "backlog item");

  if (projection.state === "empty-backlog") {
    return `Daily Brief has ${backlogPhrase} and no timed items.${unreadablePhrase}`;
  }

  return `Daily Brief shows ${timelinePhrase} with ${backlogPhrase}.${unreadablePhrase}`;
};

const countPhrase = (count: number, label: string): string => `${count} ${label}${count === 1 ? "" : "s"}`;
