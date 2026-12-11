import {
  manualVerificationUnavailableReasonDispositions,
  type ManualVerificationUnavailableReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const manualVerificationWords = {
  "local-store-not-open": "Unlock Facets to check this member's words.",
  "store-unavailable": `Facets couldn't read this member's word check on ${devicePlatform.thisDevice}.`,
  "stale-authority": "This Space just changed. Facets is catching up.",
  "manual-verification-invalid": "This member couldn't be checked. Choose another member.",
  "manual-verification-session-expired": "This word check ended. Start a new check.",
  "manual-verification-session-missing": "This word check ended. Start a new check.",
  "manual-verification-session-consumed": "This word check ended. Start a new check.",
  "manual-verification-user-presence-unavailable": `This word check needs ${devicePlatform.unlockMethod}. Try again when you can confirm.`,
  "manual-verification-peer-unavailable": "This member isn't ready for a word check yet.",
  "trust-pin-quarantined": "Word checks are paused for this member.",
  "unlock-key-binding-mismatch": `${devicePlatform.ThisDevice}'s unlock key doesn't match your data. Use your recovery phrase.`,
  "platform-unlock-proof-mismatch": `${devicePlatform.ThisDevice}'s unlock key doesn't match your data. Use your recovery phrase.`,
  "native-manual-verification-window-unavailable": "The word-check window couldn't be opened.",
  "native-manual-verification-window-unsupported": "Word checks aren't available on this device.",
  "native-manual-verification-window-timeout": "The word-check window closed before the check finished. Start a new check.",
  "invalid-native-manual-verification-input": "The word-check window couldn't be opened.",
  "invalid-native-manual-verification-output": "The word check couldn't be confirmed.",
  "manual-verification-unavailable": "This member's words couldn't be checked.",
} satisfies Record<ManualVerificationUnavailableReasonDto, string>;

const manualVerificationFixes: Partial<Record<ManualVerificationUnavailableReasonDto, FailureFix>> = {
  "manual-verification-session-expired": "retry",
  "manual-verification-session-missing": "retry",
  "manual-verification-session-consumed": "retry",
  "manual-verification-user-presence-unavailable": "retry",
  "native-manual-verification-window-timeout": "retry",
};

const isManualVerificationReason = (reason: string | null): reason is ManualVerificationUnavailableReasonDto =>
  reason !== null && Object.hasOwn(manualVerificationUnavailableReasonDispositions, reason);

export const manualVerificationFailure = (reason: string | null): FailureMeaning =>
  !isManualVerificationReason(reason) ? unreasonedFailure("Couldn't check this member's words. Try again.") : {
    words: manualVerificationWords[reason],
    fix: manualVerificationFixes[reason],
    disposition: manualVerificationUnavailableReasonDispositions[reason],
  };
