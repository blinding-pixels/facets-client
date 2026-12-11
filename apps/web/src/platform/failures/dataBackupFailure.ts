import {
  dataBackupUnavailableReasonDispositions,
  type DataBackupUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const dataBackupWords = {
  "unlock-required": "The backup couldn't continue. Unlock Facets and try again.",
  opening: `Facets is still opening your data on ${devicePlatform.thisDevice}.`,
  "connection-required": "Couldn't reach your cloud backups. Check your connection and try again.",
  "recovery-words-required": "The recovery words didn't match. Check your 24 words and try again.",
  "choose-another-file": "This backup couldn't be read. Choose another backup file.",
  "choose-save-location": "The backup couldn't be saved there. Choose another place to save it.",
  "free-space-required": "There isn't enough room for the backup. Free some space and try again.",
  "account-link-required": "The backup couldn't continue. Link your Facets account and try again.",
  "account-verification-required": "The backup couldn't continue. Verify your email and try again.",
  "account-unavailable": "Backups aren't available for this account right now.",
  "backup-unavailable": "There isn't a readable cloud backup to restore.",
  "try-again": "Your files changed while the backup was being made. Try again.",
  unavailable: "The backup couldn't be completed.",
} satisfies Record<DataBackupUnavailableReasonDto, string>;

const dataBackupFixes: Partial<Record<DataBackupUnavailableReasonDto, FailureFix>> = {
  "unlock-required": "unlock",
  "account-link-required": "link-account",
  "account-verification-required": "verify-email",
  "connection-required": "retry",
  "recovery-words-required": "retry",
  "choose-another-file": "retry",
  "choose-save-location": "retry",
  "free-space-required": "retry",
  "try-again": "retry",
};

export const dataBackupFailure = (reason: DataBackupUnavailableReasonDto): FailureMeaning => ({
  words: dataBackupWords[reason],
  fix: dataBackupFixes[reason],
  disposition: dataBackupUnavailableReasonDispositions[reason],
});
