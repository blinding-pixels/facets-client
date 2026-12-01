import {
  deliveredInviteDiscoveryUnavailableReasonDispositions,
  type DeliveredInviteDiscoveryUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";

const inviteDiscoveryWords = {
  "account-verification-required": "Verify your email to receive Space invites.",
  "account-verification-unavailable": "Email verification couldn't finish. Try again from your profile menu.",
  "account-session-invalid": "Sign in again from your profile menu to receive Space invites.",
  "account-session-expired": "Sign in again from your profile menu to receive Space invites.",
  "account-link-required": "Link your Facets account to receive Space invites.",
  "local-store-locked": "Facets is locked. Unlock it to see your invites.",
  "local-store-not-open": "Facets is still opening your data.",
  "local-unlock-required": "Facets is locked. Unlock it to see your invites.",
  "cloud-session-required": "Facets will check for invites when it reconnects.",
  "relay-unavailable": "Facets will check for invites when it reconnects.",
  "facets-relay-url-not-configured": "Receiving Space invites isn't available on this device.",
  "identity-assertion-required": "Facets is checking who sent this invite.",
  "identity-assertion-invalid": "The sender of this invite could not be verified.",
  "invite-invalid": "This invite could not be verified.",
  "sync-epoch-mismatch": "This invite is still arriving.",
  "store-unavailable": "Facets will check for invites when your data is available.",
} satisfies Record<DeliveredInviteDiscoveryUnavailableReasonDto, string>;

const inviteDiscoveryFixes: Partial<Record<DeliveredInviteDiscoveryUnavailableReasonDto, FailureFix>> = {
  "account-verification-required": "verify-email",
  "account-verification-unavailable": "verify-email",
  "account-session-invalid": "link-account",
  "account-session-expired": "link-account",
  "account-link-required": "link-account",
};

export const inviteDiscoveryFailure = (reason: DeliveredInviteDiscoveryUnavailableReasonDto): FailureMeaning => ({
  words: inviteDiscoveryWords[reason],
  fix: inviteDiscoveryFixes[reason],
  disposition: deliveredInviteDiscoveryUnavailableReasonDispositions[reason],
});
