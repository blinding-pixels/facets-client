import {
  backgroundUnavailableReasonDispositions,
  type BackgroundUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const backgroundFailureWords = {
  locked: "Facets is locked. Unlock it to continue.",
  "runtime-account-binding-unavailable": `${devicePlatform.ThisDevice}'s account isn't available right now.`,
  "grant-revoked": `${devicePlatform.ThisDevice} no longer has access to this Space.`,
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
