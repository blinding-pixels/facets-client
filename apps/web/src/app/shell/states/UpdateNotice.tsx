import { useState } from "react";
import type { SyncStatusDto } from "../../../platform/runtime";
import { formatDisplayDate } from "../../../domains/date-time";
import { usePlatform } from "../../../platform/context";
import { BusyButton } from "../../../ui/BusyButton";
import { useRuntimeStatus } from "../../providers/RuntimeStatusProvider";

const buttonClassName =
  "rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const deadlineDay = (unixMs: number): string =>
  formatDisplayDate(new Date(unixMs), { month: "long", day: "numeric" });

const daysLeftWords = (daysLeft: number): string => {
  if (daysLeft <= 0) return "today";
  if (daysLeft === 1) return "tomorrow";
  return `in ${daysLeft} days`;
};

export const updateNoticeWords = (sync: SyncStatusDto | undefined): string | null => {
  if (!sync) return null;
  const deadline = sync.updateDeadline;
  if (sync.servicePhase === "update-required") {
    const stopped = deadline
      ? `Your changes stopped syncing on ${deadlineDay(deadline.stopsSyncingAtUnixMs)}.`
      : "Your changes stopped syncing.";
    return `A new version of Facets is out. ${stopped} Update to send them. The update is free.`;
  }
  if (!deadline) return null;
  return `A new version of Facets is out. Your changes stop syncing ${daysLeftWords(deadline.daysLeft)}, on ${deadlineDay(deadline.stopsSyncingAtUnixMs)}. The update is free.`;
};

export const UpdateNotice = () => {
  const { runtimeStatus } = useRuntimeStatus();
  const { shellAdapter } = usePlatform();
  const [dismissedAtDaysLeft, setDismissedAtDaysLeft] = useState<number | null>(null);
  const [installing, setInstalling] = useState(false);
  const sync = runtimeStatus?.sync;
  const words = updateNoticeWords(sync);
  const passed = sync?.servicePhase === "update-required";
  const daysLeft = sync?.updateDeadline?.daysLeft ?? null;
  const install = shellAdapter.installUpdate;
  if (!words || !install) return null;
  if (!passed && daysLeft !== null && dismissedAtDaysLeft !== null && daysLeft >= dismissedAtDaysLeft) {
    return null;
  }
  const updateNow = async () => {
    setInstalling(true);
    await install().finally(() => setInstalling(false));
  };
  return (
    <section
      aria-label="Facets update"
      className="grid gap-xs rounded-md border border-border-muted bg-surface-low p-md text-text"
    >
      <p role="status" className="m-0">
        {words}
      </p>
      <div className="flex flex-wrap gap-xs">
        <BusyButton
          type="button"
          busy={installing}
          className={buttonClassName}
          onClick={() => void updateNow()}
        >
          {installing ? "Updating…" : "Update now"}
        </BusyButton>
        {passed || daysLeft === null ? null : (
          <button type="button" className={buttonClassName} onClick={() => setDismissedAtDaysLeft(daysLeft)}>
            Not now
          </button>
        )}
      </div>
    </section>
  );
};
