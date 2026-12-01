import type { SpaceProjectMutationStatusDto } from "@facets/contracts";
import { isSpaceRefusalReason, spaceRefusalFailure } from "../../../platform/failures";

type SpaceProjectMutationResponse = {
  status: SpaceProjectMutationStatusDto;
  denialReason: string | null;
  unavailableReason: string | null;
};

export const spaceProjectMutationFailureMessage = (
  action: string,
  response: SpaceProjectMutationResponse
): string => {
  const reason = response.status === "denied" ? response.denialReason : response.unavailableReason;
  if (isSpaceRefusalReason(reason)) {
    return spaceRefusalFailure(reason).words;
  }
  return response.status === "denied" ? `${action} isn't allowed.` : `${action} didn't go through.`;
};
