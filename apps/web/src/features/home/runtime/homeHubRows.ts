import type { QueryHomeReadModelResponseDto, QuerySpacesReadModelResponseDto } from "@facets/contracts";
import type { HomeHubRow } from "../types";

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
    ...(hasInboxThoughts ? [{ id: "inbox", label: "Inbox & Unassigned", colorTone: "muted" as const }] : []),
    ...spaceRows
  ];
};
