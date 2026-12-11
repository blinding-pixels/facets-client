import { formatDisplayTime } from "../../../../domains/date-time";
import type { SyncLinkChallengeDto } from "@facets/contracts";
import { devicePlatform } from "../../../../platform/shell";
import { BusyButton } from "../../../../ui/BusyButton";

export type CloudSyncStatus =
  | "local-only"
  | "sync-link-pending"
  | "sync-link-unavailable"
  | "sync-link-rejected"
  | "sync-link-expired"
  | "sync-link-conflict"
  | "sync-enabled"
  | "sync-unavailable"
  | "sync-reconnecting";

interface AccountCloudSyncSectionProps {
  cloudStatus: CloudSyncStatus;
  canRetryUnavailable: boolean;
  linkMode: "sync" | "account-link";
  syncHintId: string;
  syncLinkChallenge: SyncLinkChallengeDto | null;
  syncLinkPending: boolean;
  syncUnavailable: boolean;
  onOpenSyncLink: () => void;
}

export const AccountCloudSyncSection = ({
  cloudStatus,
  canRetryUnavailable,
  linkMode,
  syncHintId,
  syncLinkChallenge,
  syncLinkPending,
  syncUnavailable,
  onOpenSyncLink
}: AccountCloudSyncSectionProps) => {
  const syncActionBlocked =
    syncUnavailable ||
    cloudStatus === "sync-link-pending" ||
    cloudStatus === "sync-enabled" ||
    (cloudStatus === "sync-unavailable" && !canRetryUnavailable) ||
    (cloudStatus === "sync-reconnecting" && !canRetryUnavailable);
  const offlineWithNothingToDo =
    linkMode === "sync" &&
    !canRetryUnavailable &&
    (cloudStatus === "sync-unavailable" || cloudStatus === "sync-reconnecting");
  if (
    (cloudStatus === "sync-enabled" && !syncLinkPending && syncLinkChallenge === null) ||
    offlineWithNothingToDo
  ) {
    return null;
  }

  return (
    <div className="grid gap-xs border-t border-border-muted pt-sm">
      <BusyButton
        type="button"
        className="rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:opacity-60"
        disabled={syncActionBlocked}
        busy={syncLinkPending}
        aria-describedby={syncHintId}
        onClick={onOpenSyncLink}
      >
        {syncLinkPending
          ? "Opening your browser…"
          : syncButtonLabel(cloudStatus, linkMode, canRetryUnavailable)}
      </BusyButton>
      <p id={syncHintId} className="m-0 text-label-sm text-text-secondary">
        {syncHint(cloudStatus, syncUnavailable, linkMode, canRetryUnavailable)}
      </p>
      {syncLinkChallenge ? (
        <p className="m-0 text-label-sm text-text-secondary">
          Link code {syncLinkChallenge.shortCode}. Expires{" "}
          <time dateTime={syncLinkChallenge.expiresAt}>
            {formatChallengeExpiry(syncLinkChallenge.expiresAt)}
          </time>
          . Keep Facets open until linking finishes.
        </p>
      ) : null}
    </div>
  );
};

const linkedAccountStatuses: readonly CloudSyncStatus[] = [
  "sync-enabled",
  "sync-unavailable",
  "sync-reconnecting",
];

function syncButtonLabel(
  status: CloudSyncStatus,
  linkMode: "sync" | "account-link",
  canRetryUnavailable: boolean,
): string {
  if (linkMode === "account-link") {
    return linkedAccountStatuses.includes(status) ? "Account linked" : "Link account";
  }
  if (status === "sync-enabled") {
    return "Sync on";
  }
  if ((status === "sync-unavailable" || status === "sync-reconnecting") && canRetryUnavailable) {
    return "Link account";
  }
  return "Turn on sync";
}

function syncHint(
  status: CloudSyncStatus,
  syncUnavailable: boolean,
  linkMode: "sync" | "account-link",
  canRetryUnavailable: boolean,
): string {
  if (syncUnavailable) {
    return linkMode === "account-link"
      ? "Finish setting up Facets before linking your account."
      : "Finish setting up Facets before turning on sync.";
  }
  if (status === "sync-link-pending") {
    return "Approve the link in your browser.";
  }
  if (linkMode === "account-link") {
    return linkedAccountStatuses.includes(status)
      ? `${devicePlatform.ThisDevice} is linked to your account.`
      : `Opens the Facets website so you can link ${devicePlatform.thisDevice} to your account.`;
  }
  if (status === "sync-enabled") {
    return "Sync is on.";
  }
  if ((status === "sync-unavailable" || status === "sync-reconnecting") && canRetryUnavailable) {
    return `Opens the Facets website so you can link ${devicePlatform.thisDevice} to your account.`;
  }
  return `Opens the Facets website so you can turn on sync for ${devicePlatform.thisDevice}.`;
}

function formatChallengeExpiry(expiresAt: string): string {
  const parsed = new Date(expiresAt);
  if (Number.isNaN(parsed.getTime())) {
    return "soon";
  }
  return formatDisplayTime(parsed);
}
