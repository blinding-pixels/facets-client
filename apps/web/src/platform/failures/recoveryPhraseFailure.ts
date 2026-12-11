import {
  recoveryPhraseUnavailableReasonDispositions,
  type RecoveryPhraseUnavailableReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const words = {
  "native-recovery-window-timeout": "This took too long. Please try again.",
  "native-recovery-window-unavailable": "Facets couldn't open the recovery phrase window.",
  "platform-unlock-required": `Confirm with ${devicePlatform.unlockMethod} to see your recovery phrase.`,
  "fresh-proof-required": `Confirm with ${devicePlatform.unlockMethod} to see your recovery phrase.`,
  "platform-unlock-cancelled": `Your recovery phrase wasn't shown. Confirm with ${devicePlatform.unlockMethod} to try again.`,
  "platform-unlock-authorization-failed": `${devicePlatform.unlockMethod} wasn't confirmed. Try again.`,
  "platform-unlock-timeout": `${devicePlatform.unlockMethod} wasn't confirmed in time. Try again.`,
  "unlock-key-binding-mismatch": `${devicePlatform.ThisDevice} couldn't confirm your Facets account, so your recovery phrase wasn't shown.`,
  "platform-unlock-proof-mismatch": `${devicePlatform.ThisDevice} couldn't confirm your Facets account, so your recovery phrase wasn't shown.`,
  "local-unlock-required": "Unlock Facets to see your recovery phrase.",
  "recovery-phrase-confirmation-unavailable": "Facets couldn't check your words right now. Please try again in a moment.",
} satisfies Record<RecoveryPhraseUnavailableReasonDto, string>;

const fixes: Partial<Record<RecoveryPhraseUnavailableReasonDto, FailureFix>> = {
  "native-recovery-window-timeout": "retry",
  "platform-unlock-required": "retry",
  "fresh-proof-required": "retry",
  "platform-unlock-cancelled": "retry",
  "platform-unlock-authorization-failed": "retry",
  "platform-unlock-timeout": "retry",
  "local-unlock-required": "retry",
  "recovery-phrase-confirmation-unavailable": "retry",
};

export const recoveryPhraseFailure = (reason: RecoveryPhraseUnavailableReasonDto | null | undefined): FailureMeaning => reason ? {
  words: words[reason],
  fix: fixes[reason],
  disposition: recoveryPhraseUnavailableReasonDispositions[reason],
} : unreasonedFailure("Facets couldn't show your recovery phrase. Try again.");
