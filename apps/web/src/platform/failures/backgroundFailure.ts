import {
  backgroundUnavailableReasonDispositions,
  type BackgroundUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";

const backgroundFailureWords = {
  locked: "Facets is locked. Unlock it to continue.",
  "runtime-account-binding-unavailable": "This Mac's account isn't available right now.",
  "grant-revoked": "This Mac no longer has access to this Space.",
  "provider-unavailable": "Activity isn't available right now.",
  unavailable: "Activity isn't available right now.",
} satisfies Record<BackgroundUnavailableReasonDto, string>;

const backgroundFailureFixes: Partial<Record<BackgroundUnavailableReasonDto, FailureFix>> = {
  locked: "unlock",
};

export const backgroundUnavailableFailure = (reason: BackgroundUnavailableReasonDto): FailureMeaning => ({
  words: backgroundFailureWords[reason],
  fix: backgroundFailureFixes[reason],
  disposition: backgroundUnavailableReasonDispositions[reason],
});
