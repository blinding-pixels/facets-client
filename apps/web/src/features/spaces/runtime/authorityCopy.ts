import type { SpaceInviteDeliveryDto } from "@facets/contracts";
import { isSpaceRefusalReason, spaceRefusalFailure } from "../../../platform/failures";

export const inviteDeliveryCopy = (delivery: SpaceInviteDeliveryDto): string => {
  switch (delivery) {
    case "waiting-for-connection":
      return "This invite will be sent when you're online.";
    case "space-full":
      return "This Space is full. The invite will be sent once there is a free seat.";
    case "billing-blocked":
      return "Billing for this Space needs attention. The invite will be sent once it's sorted.";
    case "sending":
      return "Sending";
    case "sent":
      return "Invite sent.";
  }
};

export const inviteEmailKey = (email: string): string => email.trim().toLowerCase();

export const BILLING_TROUBLE_COPY =
  "We're having some trouble processing your billing. Please write to us if this issue persists.";

export const describeSpaceMutationFailure = (
  action: "invite" | "remove" | "role",
  reason: string | null
): string => {
  if (isSpaceRefusalReason(reason)) {
    return spaceRefusalFailure(reason).words;
  }

  if (action === "invite") {
    return "Facets could not invite that collaborator.";
  }

  if (action === "role") {
    return "Facets could not change that role.";
  }

  return "Facets could not remove that member.";
};
