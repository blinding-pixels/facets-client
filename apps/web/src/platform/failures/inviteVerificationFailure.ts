import {
  inviteVerificationUnavailableReasonDispositions,
  type InviteVerificationUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureMeaning } from "./failureMeaning";

const inviteVerificationWords = {
  "identity-assertion-publication-pending": "Facets is finishing invite setup.",
  "identity-assertion-publication-failed": "Facets is still setting up invites.",
} satisfies Record<InviteVerificationUnavailableReasonDto, string>;

export const inviteVerificationFailure = (reason: InviteVerificationUnavailableReasonDto): FailureMeaning => ({
  words: inviteVerificationWords[reason],
  disposition: inviteVerificationUnavailableReasonDispositions[reason],
});
