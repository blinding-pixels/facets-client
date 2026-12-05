import type { UnsentWorkCountsDto } from "@facets/contracts";

export const hasUnsentWork = (counts: UnsentWorkCountsDto): boolean =>
  counts.changes + counts.invites + counts.membershipSteps + counts.uploads > 0;

export const stillSyncingLine = (counts: UnsentWorkCountsDto): string | null =>
  hasUnsentWork(counts) ? "Facets finishes syncing while your Mac is awake." : null;
