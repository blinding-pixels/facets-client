import type { QueryOwnMemberReturnRequestsResponseDto } from "@facets/contracts";
import type { OwnMemberReturnNoticesViewModel } from "../types";

export const OWN_MEMBER_RETURN_UNAVAILABLE_COPY =
  "No one in this Space could confirm you. Ask a member to invite you again.";

export const buildOwnMemberReturnNoticesView = (
  response: QueryOwnMemberReturnRequestsResponseDto | null,
): OwnMemberReturnNoticesViewModel => ({
  unavailable: (response?.requests ?? [])
    .filter((request) => request.state === "unavailable")
    .map((request) => ({
      requestId: request.requestId,
      message: OWN_MEMBER_RETURN_UNAVAILABLE_COPY,
    })),
});
