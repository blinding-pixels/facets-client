import type { QueryHomeReadModelResponseDto, QuerySpacesReadModelResponseDto } from "@facets/contracts";
import type { HomeHubRow } from "../types";

export const INBOX_ROW_ID = "inbox";

export const buildHomeHubRows = (
  snapshot: Pick<QueryHomeReadModelResponseDto, "quickThoughts">,
  spacesSnapshot?: Pick<QuerySpacesReadModelResponseDto, "spaces"> | null
): HomeHubRow[] => {
  const hasInboxThoughts = snapshot.quickThoughts.length > 0;
  const spaceRows = (spacesSnapshot?.spaces ?? []).map((space) => ({
    id: space.spaceId,
    label: space.name,
    colorTone: space.colorTone
  }));

  return [
    ...(hasInboxThoughts ? [{ id: INBOX_ROW_ID, label: "Inbox & Unassigned", colorTone: "muted" as const }] : []),
    ...spaceRows
  ];
};
