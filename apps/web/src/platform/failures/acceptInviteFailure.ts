import {
  acceptSpaceInviteUnavailableReasonDispositions,
  type AcceptSpaceInviteUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";

const acceptInviteWords = {
  "account-verification-required": "Verify your email before accepting Space invites.",
  "connection-required": "You need to be online to accept this invite.",
  "local-store-locked": "Facets is locked. Unlock it to accept this invite.",
  "local-store-not-open": "Facets is still opening your data.",
  "invite-expired": "That invite has expired.",
  "invite-revoked": "That invite was revoked.",
  "invite-material-required": "This invite is still arriving.",
  "space-grant-required": "This invite is still arriving.",
  "space-authority-unavailable": "This device doesn't have access to accept this invite.",
  "invite-unavailable": "This invite is no longer available.",
} satisfies Record<AcceptSpaceInviteUnavailableReasonDto, string>;

const acceptInviteFixes: Partial<Record<AcceptSpaceInviteUnavailableReasonDto, FailureFix>> = {
  "account-verification-required": "verify-email",
  "connection-required": "retry",
};

export const acceptInviteFailure = (reason: AcceptSpaceInviteUnavailableReasonDto): FailureMeaning => ({
  words: acceptInviteWords[reason],
  fix: acceptInviteFixes[reason],
  disposition: acceptSpaceInviteUnavailableReasonDispositions[reason],
});
