import type { UnsentWorkCountsDto } from "@facets/contracts";

export const hasUnsentWork = (counts: UnsentWorkCountsDto): boolean =>
  counts.changes + counts.invites + counts.membershipSteps + counts.uploads > 0;

const counted = (count: number, one: string, many: string): string | null =>
  count === 0 ? null : count === 1 ? one : `${count} ${many}`;

export const stillSyncingLine = (counts: UnsentWorkCountsDto): string | null => {
  const parts = [
    counted(counts.changes, "1 change", "changes"),
    counted(counts.invites, "1 invite", "invites"),
    counted(counts.membershipSteps, "1 member update", "member updates"),
    counted(counts.uploads, "1 upload", "uploads"),
  ].filter((part): part is string => part !== null);
  return parts.length === 0 ? null : `Still syncing: ${parts.join(", ")}. Keep your Mac awake to finish.`;
};
