import { syncHistoryStopReasonDispositions, type SyncHistoryStopReasonDto } from "@facets/contracts";
import type { FailureMeaning } from "./failureMeaning";

const syncHistoryStopWords = {
  "relay-history-behind": () =>
    "Not syncing. Your changes are saved on this device and will sync when the server is repaired.",
  "relay-history-forked": (spaceName: string) =>
    `Syncing for ${spaceName} is paused. The server's membership record disagrees with this device's. Your work is safe here; Facets support needs to repair the server.`,
} satisfies Record<SyncHistoryStopReasonDto, (spaceName: string) => string>;

export const isSyncHistoryStopReason = (reason: string): reason is SyncHistoryStopReasonDto =>
  Object.hasOwn(syncHistoryStopReasonDispositions, reason);

export const syncHistoryStopFailure = (reason: SyncHistoryStopReasonDto, spaceName: string): FailureMeaning => ({
  words: syncHistoryStopWords[reason](spaceName),
  disposition: syncHistoryStopReasonDispositions[reason],
});
