import type { HomeDailyBriefBacklogItem } from "../../../../domains/home-dashboard";
import { ReminderTimeActions, type SharedReminderSurfaceState } from "../../../shared-surfaces";
import { DailyBriefItemTitle, DailyBriefMovableRow } from "./DailyBriefMovableRow";
import { isMovable, type DailyBriefDrag, type DailyBriefMovable } from "./dailyBriefMove";

interface DailyBriefBacklogListProps {
  items: HomeDailyBriefBacklogItem[];
  reminders?: SharedReminderSurfaceState;
  canMove: boolean;
  drag: DailyBriefDrag;
  onPickUp: (item: DailyBriefMovable) => void;
}

const ROW = "grid grid-cols-[minmax(0,1fr)_7rem] items-center gap-sm rounded-control px-sm py-xs";

export const DailyBriefBacklogList = ({ items, reminders, canMove, drag, onPickUp }: DailyBriefBacklogListProps) => (
  <section className="grid gap-xs" aria-labelledby="daily-brief-backlog-heading">
    <div className="flex items-center justify-between gap-md">
      <h3 id="daily-brief-backlog-heading" className="m-0 text-body-sm">
        Backlog
      </h3>
      <span className="text-label-sm text-text-secondary">
        {items.length} {items.length === 1 ? "item" : "items"}
      </span>
    </div>
    {items.length > 0 ? (
      <ol className="m-0 grid gap-xs p-0" aria-label="Daily Brief backlog">
        {items.map((item) => {
          const row = (
            <>
              <DailyBriefItemTitle title={item.title} spaceName={item.spaceName} />
              <span className="justify-self-end text-label-sm text-text-secondary">{reasonLabel(item.reason)}</span>
            </>
          );
          return (
            <li key={item.id} className="rounded-control border border-border-muted bg-surface">
              {canMove && isMovable(item) ? (
                <DailyBriefMovableRow item={item} label={[item.title, item.spaceName, reasonLabel(item.reason)].filter(Boolean).join(", ")} className={ROW} drag={drag} onPickUp={onPickUp}>
                  {row}
                </DailyBriefMovableRow>
              ) : (
                <div className={ROW}>{row}</div>
              )}
              {item.reminder && reminders?.kind === "available" ? (
                <BacklogReminderActions title={item.title} reminder={item.reminder} reminders={reminders} />
              ) : null}
            </li>
          );
        })}
      </ol>
    ) : (
      <p className="m-0 rounded-control border border-border-muted bg-surface px-sm py-xs text-text-secondary">
        Backlog clear.
      </p>
    )}
  </section>
);

const reasonLabel = (reason: HomeDailyBriefBacklogItem["reason"]): string => {
  if (reason === "untimed-today") {
    return "Anytime today";
  }
  return "Overdue";
};

const BacklogReminderActions = ({
  title,
  reminder,
  reminders
}: {
  title: string;
  reminder: NonNullable<HomeDailyBriefBacklogItem["reminder"]>;
  reminders: Extract<SharedReminderSurfaceState, { kind: "available" }>;
}) => (
  <div className="flex flex-wrap gap-xs px-sm pb-xs">
    <ReminderTimeActions
      title={title}
      busy={reminders.isMutating}
      onSnooze={(until) => void reminders.snoozeReminder?.(reminder, until)?.catch(() => undefined)}
      onClear={() => void reminders.dismissReminder?.(reminder, reminder.occurrence)?.catch(() => undefined)}
    />
  </div>
);
