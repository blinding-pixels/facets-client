import { useEffect, useId, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { deviceTimeZone, formatDaySpan, formatDisplayDateTime, formatDisplayTime } from "../../../../domains/date-time";
import type { HomeDailyBriefBacklogItem, HomeDailyBriefTimelineItem } from "../../../../domains/home-dashboard";
import { ModalDialog } from "../../../../ui/ModalDialog";
import { useLiveAnnouncer } from "../../../../ui/LiveAnnouncer";
import { RepeatDeleteDialog, assigneeLabel, type SharedSurfaceItemChange, type SharedSurfaceItemRef } from "../../../shared-surfaces";
import { briefItemDomId, isMovable, type DailyBriefMovable } from "./dailyBriefMove";

export type DailyBriefItem = HomeDailyBriefTimelineItem | HomeDailyBriefBacklogItem;

type DailyBriefAction = "quick-view" | "mark-done" | "snooze-hour" | "snooze-tomorrow" | "move" | "open" | "delete";

const LABEL: Record<DailyBriefAction, string> = {
  "quick-view": "Quick view",
  "mark-done": "Mark done",
  "snooze-hour": "Snooze 1 hour",
  "snooze-tomorrow": "Snooze until tomorrow",
  move: "Move on timeline",
  open: "Open in Space",
  delete: "Delete"
};

const KIND: Record<DailyBriefItem["type"], "event" | "task" | "reminder"> = { calendar: "event", tasks: "task", reminders: "reminder" };

export const dailyBriefWhen = (item: DailyBriefItem): string =>
  "reason" in item
    ? item.reason === "overdue" ? "Overdue" : "Anytime today"
    : formatDaySpan(item.at, item.endsAt, (iso) => formatDisplayTime(new Date(iso))) ?? "All day";

const refOf = (item: DailyBriefItem): SharedSurfaceItemRef | null =>
  item.spaceId ? { ...item, spaceId: item.spaceId } : null;

interface DailyBriefItemActionsOptions {
  canMove: boolean;
  changeItem: (item: SharedSurfaceItemRef, change: SharedSurfaceItemChange) => Promise<boolean>;
  onOpenItem: (item: SharedSurfaceItemRef) => void;
  onPickUp: (item: DailyBriefMovable) => void;
}

export interface DailyBriefRowActions {
  rowProps: (item: DailyBriefItem) => {
    "aria-haspopup": "menu";
    "aria-expanded": boolean;
    "aria-keyshortcuts": string;
    onContextMenu: (event: MouseEvent<HTMLElement>) => void;
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
  };
  quickView: (item: DailyBriefItem) => void;
  menu: (item: DailyBriefItem) => ReactNode;
}

export const useDailyBriefItemActions = ({ canMove, changeItem, onOpenItem, onPickUp }: DailyBriefItemActionsOptions) => {
  const [menu, setMenu] = useState<{ id: string; invoker: HTMLElement } | null>(null);
  const [quick, setQuick] = useState<DailyBriefItem | null>(null);
  const [deleting, setDeleting] = useState<DailyBriefItem | null>(null);
  const { announceAssertive } = useLiveAnnouncer();

  const offered = (item: DailyBriefItem, inMenu: boolean): DailyBriefAction[] => {
    if (!item.spaceId) return inMenu ? ["quick-view"] : [];
    const overdueReminder = item.type === "reminders" && "reason" in item && item.reason === "overdue";
    return [
      ...(inMenu ? (["quick-view"] as const) : []),
      ...(item.type === "calendar" ? [] : (["mark-done"] as const)),
      ...(overdueReminder ? (["snooze-hour", "snooze-tomorrow"] as const) : []),
      ...(canMove && isMovable(item) ? (["move"] as const) : []),
      "open",
      "delete"
    ];
  };

  const change = async (item: DailyBriefItem, change: SharedSurfaceItemChange, done: string) => {
    const ref = refOf(item);
    if (ref && (await changeItem(ref, change))) announceAssertive(`${item.title} ${done}.`);
  };

  const run = (item: DailyBriefItem, action: DailyBriefAction) => {
    const ref = refOf(item);
    switch (action) {
      case "quick-view": return setQuick(item);
      case "mark-done": return void change(item, { kind: "done" }, "marked done");
      case "snooze-hour": return void change(item, { kind: "snooze", until: { kind: "inAnHour" } }, "snoozed for an hour");
      case "snooze-tomorrow":
        return void change(item, { kind: "snooze", until: { kind: "tomorrow", deviceTimeZone: deviceTimeZone() } }, "snoozed until tomorrow");
      case "move": return isMovable(item) ? onPickUp(item) : undefined;
      case "open": return ref ? onOpenItem(ref) : undefined;
      case "delete":
        return asksWhichRepeat(item) ? setDeleting(item) : void change(item, { kind: "delete", onlyThisOne: false }, "deleted");
    }
  };

  const closeMenu = (restoreFocus: boolean) => {
    if (restoreFocus) menu?.invoker.focus();
    setMenu(null);
  };

  const actions: DailyBriefRowActions = {
    rowProps: (item) => ({
      "aria-haspopup": "menu",
      "aria-expanded": menu?.id === item.id,
      "aria-keyshortcuts": "Shift+F10",
      onContextMenu: (event) => {
        event.preventDefault();
        setMenu({ id: item.id, invoker: event.currentTarget });
      },
      onKeyDown: (event) => {
        if ((event.shiftKey && event.key === "F10") || event.key === "ContextMenu") {
          event.preventDefault();
          setMenu({ id: item.id, invoker: event.currentTarget });
        }
      }
    }),
    quickView: setQuick,
    menu: (item) =>
      menu?.id === item.id ? (
        <DailyBriefItemMenu
          title={item.title}
          actions={offered(item, true)}
          onClose={closeMenu}
          onRun={(action) => {
            closeMenu(action !== "move");
            run(item, action);
          }}
        />
      ) : null
  };

  const dialogs = (
    <>
      {quick ? (
        <DailyBriefQuickView
          item={quick}
          actions={offered(quick, false)}
          onClose={() => setQuick(null)}
          onRun={(action) => {
            setQuick(null);
            document.getElementById(briefItemDomId(quick.id))?.focus();
            run(quick, action);
          }}
        />
      ) : null}
      {deleting ? (
        <RepeatDeleteDialog
          kind={KIND[deleting.type]}
          repeats={deleting.details?.repeats}
          title={deleting.title}
          onCancel={() => setDeleting(null)}
          onDelete={(onlyThisOne) => {
            setDeleting(null);
            void change(deleting, { kind: "delete", onlyThisOne }, "deleted");
          }}
        />
      ) : null}
    </>
  );

  return { actions, dialogs };
};

const asksWhichRepeat = (item: DailyBriefItem): boolean =>
  Boolean(item.occurrence) && !(item.type === "reminders" && !item.details?.repeats);

const menuItemClass =
  "w-full rounded-control px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const DailyBriefItemMenu = ({
  title,
  actions,
  onClose,
  onRun
}: {
  title: string;
  actions: DailyBriefAction[];
  onClose: (restoreFocus: boolean) => void;
  onRun: (action: DailyBriefAction) => void;
}) => {
  const ref = useRef<HTMLDivElement | null>(null);
  const items = () => [...(ref.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];
  useEffect(() => items()[0]?.focus(), []);
  return (
    <div
      ref={ref}
      role="menu"
      aria-label={`${title} actions`}
      tabIndex={-1}
      className="absolute right-xs top-full z-50 grid min-w-48 rounded-control border border-border-muted bg-surface p-2xs shadow-soft"
      onBlur={(event) => {
        if (!ref.current?.contains(event.relatedTarget as Node | null)) onClose(false);
      }}
      onKeyDown={(event) => {
        const all = items();
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[event.key];
        if (event.key === "Escape" || event.key === "Tab") {
          event.preventDefault();
          onClose(true);
        } else if (next !== undefined) {
          event.preventDefault();
          all[(next + all.length) % all.length]?.focus();
        }
      }}
    >
      {actions.map((action) => (
        <button key={action} type="button" role="menuitem" tabIndex={-1} className={`${menuItemClass} ${action === "delete" ? "text-danger" : ""}`} onClick={() => onRun(action)}>
          {LABEL[action]}
        </button>
      ))}
    </div>
  );
};

const actionButtonClass =
  "rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const DailyBriefQuickView = ({
  item,
  actions,
  onClose,
  onRun
}: {
  item: DailyBriefItem;
  actions: DailyBriefAction[];
  onClose: () => void;
  onRun: (action: DailyBriefAction) => void;
}) => {
  const headingId = useId();
  const closeRef = useRef<HTMLButtonElement | null>(null);
  const { details } = item;
  const rows: Array<[string, string | null | undefined]> = [
    ["When", item.type !== "calendar" && "reason" in item && item.reason === "overdue" && details?.at
      ? `Overdue, due ${formatDisplayDateTime(new Date(details.at), { dateStyle: "medium", timeStyle: "short" })}`
      : dailyBriefWhen(item)],
    ["Repeats", details?.repeats],
    ["Priority", details?.priority && details.priority[0].toUpperCase() + details.priority.slice(1)],
    ["Location", details?.location],
    ["Assigned", details && item.type !== "calendar" ? assigneeLabel(details.assignees) : null]
  ];
  return (
    <ModalDialog labelledBy={headingId} initialFocusRef={closeRef} onDismiss={onClose} restoreFocusOnClose size="compact">
      <header className="grid gap-2xs">
        <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
          {item.title}
        </h2>
        <p className="m-0 text-body-sm text-text-secondary">
          {KIND[item.type][0].toUpperCase() + KIND[item.type].slice(1)}
          {item.spaceName ? ` in ${item.spaceName}` : ""}
        </p>
      </header>
      <dl className="m-0 grid grid-cols-[7rem_minmax(0,1fr)] gap-x-sm gap-y-2xs">
        {rows.filter(([, value]) => value).map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-label-sm text-text-secondary">{label}</dt>
            <dd className="m-0">{value}</dd>
          </div>
        ))}
      </dl>
      <div className="flex flex-wrap justify-end gap-xs">
        {actions.map((action) => (
          <button key={action} type="button" className={`${actionButtonClass} ${action === "delete" ? "text-danger" : ""}`} onClick={() => onRun(action)}>
            {LABEL[action]}
          </button>
        ))}
        <button ref={closeRef} type="button" className={actionButtonClass} onClick={onClose}>
          Close
        </button>
      </div>
    </ModalDialog>
  );
};
