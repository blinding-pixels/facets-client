import {
  type AccountLinkStateDto,
  type RelayReadinessDto,
  type SyncLinkUnavailableReasonDto,
  type SyncStatusDto
} from "@facets/contracts";
import { relayUnavailableFailure } from "../../../platform/failures";
import type { CloudSyncStatus } from "../components/AccountCloudSyncSection";
export function cloudStatusFromSyncLinkReason(reason?: SyncLinkUnavailableReasonDto | null): CloudSyncStatus {
  if (reason == null) {
    return "sync-link-unavailable";
  }
  const statuses = {
    "sync-link-expired": "sync-link-expired",
    "sync-link-challenge-missing": "sync-link-expired",
    "sync-link-conflict": "sync-link-conflict",
    "sync-link-invalid": "sync-link-rejected",
    "sync-link-stale": "sync-link-rejected",
    "sync-link-acknowledgement-invalid": "sync-link-rejected",
    "sync-link-url-untrusted": "sync-link-rejected",
    "sync-link-subject-mismatch": "sync-link-rejected",
    "sync-link-service-unavailable": "sync-link-unavailable",
    "external-browser-unavailable": "sync-link-unavailable",
    "local-unlock-required": "sync-link-unavailable",
    "local-store-locked": "sync-link-unavailable",
    "local-store-not-open": "sync-link-unavailable",
    "local-onboarding-required": "sync-link-unavailable",
    "account-authority-required": "sync-link-rejected",
  } satisfies Record<SyncLinkUnavailableReasonDto, CloudSyncStatus>;
  return statuses[reason];
}

export function isAccountLinkMode(state: AccountLinkStateDto): boolean {
  return state !== "not-linked" && state !== "linked";
}

export function cloudStatusFromAccountLinkState(
  state: AccountLinkStateDto,
  syncStatus: SyncStatusDto | null | undefined,
  relayStatus: RelayReadinessDto | null | undefined,
): CloudSyncStatus {
  switch (state) {
    case "linked":
      return cloudStatusFromRelayStatus(relayStatus, syncStatus);
    case "link-unavailable":
      return "sync-link-unavailable";
    case "restore-relink-required":
      return "local-only";
    case "not-linked":
      return "local-only";
  }
}

export function isSettledLocalLinkOutcome(status: CloudSyncStatus): boolean {
  return (
    status === "sync-enabled" ||
    status === "sync-link-unavailable" ||
    status === "sync-link-rejected" ||
    status === "sync-link-expired" ||
    status === "sync-link-conflict"
  );
}

function cloudStatusFromRelayStatus(
  relayStatus: RelayReadinessDto | null | undefined,
  syncStatus: SyncStatusDto | null | undefined,
): CloudSyncStatus {
  if (relayStatus?.state === "ready") {
    return "sync-enabled";
  }
  if (relayStatus?.unavailableReason) {
    return relayUnavailableFailure(relayStatus.unavailableReason).disposition === "wait"
      ? "sync-reconnecting" : "sync-unavailable";
  }
  if (relayStatus) {
    return "sync-unavailable";
  }
  return cloudStatusFromSyncStatus(syncStatus);
}

function cloudStatusFromSyncStatus(
  syncStatus: SyncStatusDto | null | undefined,
): CloudSyncStatus {
  if (!syncStatus) {
    return "local-only";
  }
  if (syncStatus.unavailableReason) {
    return relayUnavailableFailure(syncStatus.unavailableReason).disposition === "wait"
      ? "sync-reconnecting" : "sync-unavailable";
  }
  if (syncStatus.pendingReconnect) return "sync-reconnecting";
  if (
    syncStatus.transport === "available" ||
    syncStatus.servicePhase === "online"
  ) {
    return "sync-enabled";
  }
  return "local-only";
}
