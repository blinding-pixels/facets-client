import type { QuerySpacesReadModelResponseDto, SpaceDetailReadModelDto } from "@facets/contracts";
import { shellSpacesFromSnapshot } from "../../../platform/read-models";
import { findSpace } from "./routeData";

export const spaceRoutePresentation = (
  spaceId: string,
  catalogSnapshot: QuerySpacesReadModelResponseDto | null,
  detail: SpaceDetailReadModelDto | null,
) => {
  const detailSpace = detail?.space ?? null;
  const catalogSpace = catalogSnapshot ? findSpace(catalogSnapshot, spaceId) : null;

  const membershipStatus = catalogSpace && catalogSpace.membershipStatus !== "active"
    ? catalogSpace.membershipStatus : detailSpace?.membershipStatus ?? catalogSpace?.membershipStatus;

  return {
    canPublish: membershipStatus === "active" && (detailSpace?.canPublish ?? catalogSpace?.canPublish ?? false),
    readOnlyReason: membershipStatus === "active" ? undefined : membershipStatus,
    presentationSpaceName: detailSpace?.name ?? catalogSpace?.name ?? "Space",
    presentationShellSpaces: catalogSnapshot ? shellSpacesFromSnapshot(catalogSnapshot) : [],
  };
};
