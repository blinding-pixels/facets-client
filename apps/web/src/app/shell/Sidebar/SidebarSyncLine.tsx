import { useEffect, useId, useState } from "react";
import { useRuntimeStatus } from "../../providers/RuntimeStatusProvider";
import { hasUnsentWork, type SyncStatusDto } from "../../../platform/runtime";
import { isSyncHistoryStopReason, relayUnavailableFailure } from "../../../platform/failures";
import { requestAccountVerificationSurface } from "../../../platform/account";
import { useFailureReport } from "../../../ui/error-slip";
import { SidebarSyncActivityList } from "./SidebarSyncActivity";

const syncHasStopped = (sync: SyncStatusDto): boolean =>
  sync.state === "error" ||
  sync.servicePhase === "error" ||
  sync.waits.some((wait) => isSyncHistoryStopReason(wait.class));

export const syncLineWords = (sync: SyncStatusDto | undefined): string => {
  if (!sync) {
    return "Offline";
  }
  if (sync.servicePhase === "update-required") {
    return syncPhaseWords["update-required"];
  }
  if (syncHasStopped(sync)) {
    return "Not syncing";
  }
  if (sync.unavailableReason) {
    const failure = relayUnavailableFailure(sync.unavailableReason);
    if (failure.disposition !== "act") return failure.words;
  }
  if (sync.pendingReconnect) return "Waiting to connect";
  if (sync.state === "online" || sync.servicePhase === "online") {
    return hasUnsentWork(sync.unsentWork) ? "Syncing…" : "All changes sent";
  }
  return syncPhaseWords[sync.servicePhase];
};

const syncPhaseWords = {
  disabled: "Sync off",
  "local-only": "Sync off",
  "waiting-for-unlock": "Offline",
  "waiting-for-account": "Offline",
  "waiting-for-verification": "Verify email to sync",
  "waiting-for-grant": "Connecting…",
  "waiting-for-runtime-material": "Connecting…",
  "waiting-for-relay": "Waiting to connect",
  connecting: "Connecting…",
  paused: "Sync paused",
  backoff: "Waiting to connect",
  stopped: "Waiting to connect",
  error: "Not syncing",
  online: "All changes sent",
  "update-required": "Update Facets to keep syncing",
} satisfies Record<SyncStatusDto["servicePhase"], string>;

export const SidebarSyncLine = () => {
  const { backgroundFailure, refreshStatus, runtimeStatus, unlock } = useRuntimeStatus();
  const report = useFailureReport("background");
  const [statusWords, setStatusWords] = useState<string | null>(null);
  useEffect(() => {
    setStatusWords(backgroundFailure ? report(backgroundFailure, {
      retry: { label: "Try again", run: () => void refreshStatus() },
      unlock: { label: "Unlock", run: () => void unlock() },
      "link-account": { label: "Link account", run: requestAccountVerificationSurface },
      "verify-email": { label: "Verify email", run: requestAccountVerificationSurface },
    }) : null);
  }, [backgroundFailure, refreshStatus, report, unlock]);
  const [open, setOpen] = useState(false);
  const listId = useId();
  const sync = runtimeStatus?.sync;
  const words = (sync && syncHasStopped(sync) ? null : statusWords) ?? syncLineWords(sync);

  return (
    <div className="grid gap-2xs">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={`Sync: ${words}`}
        className="justify-self-stretch rounded-control px-xs py-2xs text-left text-label-sm text-text-secondary hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        onClick={() => setOpen((current) => !current)}
      >
        {words}
      </button>
      <SidebarSyncActivityList listId={listId} open={open} />
    </div>
  );
};
