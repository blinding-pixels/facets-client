import type { RecoveryRestoreStatusDto } from "@facets/contracts";
import type { BackendCommandDto } from "../../platform/runtime";
import { devicePlatform } from "../../platform/shell";

export const restoreStatusFromCommand = (
  command: BackendCommandDto
): RecoveryRestoreStatusDto => {
  if (command.status === "applied") {
    return {
      state: "restore-confirmed",
      failureReason: null,
      verifiedAt: null
    };
  }

  return {
    state:
      command.unavailableReason === "portable-recovery-required"
        ? "restore-relink-required"
        : "restore-unavailable",
    failureReason: mapRestoreFailureReason(command.unavailableReason),
    verifiedAt: null
  };
};

export const restoreStatusFromError = (): RecoveryRestoreStatusDto => ({
  state: "restore-unavailable",
  failureReason: "restore-provider-unavailable",
  verifiedAt: null
});

export const recoveryRestoreStatusMessage = (
  status: RecoveryRestoreStatusDto
): string => {
  switch (status.state) {
    case "restore-in-progress":
      return "Opening recovery…";
    case "restore-confirmed":
      return "Access restored. Opening Facets…";
    case "restore-relink-required":
      return `Link your account to finish opening Facets on ${devicePlatform.thisDevice}.`;
    case "restore-failed":
      return recoveryRestoreFailureMessage(status.failureReason);
    case "restore-unavailable":
      return recoveryRestoreFailureMessage(status.failureReason);
    case "restore-ready":
    default:
      return "Use recovery only when normal unlock is not available.";
  }
};

const mapRestoreFailureReason = (
  reason?: string | null
): RecoveryRestoreStatusDto["failureReason"] => {
  switch (reason) {
    case "recovery-phrase-mismatch":
    case "recovery-proof-invalid":
    case "recovery-phrase-incomplete":
      return "recovery-phrase-invalid";
    case "account-recovery-cooling-down":
      return "recovery-phrase-rate-limited";
    case "fresh-recovery-proof-required":
    case "platform-unlock-required":
    case "account-link-required":
    case "platform-unlock-key-required":
      return "restore-account-link-required";
    case "portable-recovery-required":
      return "restore-account-link-required";
    case "main-store-missing":
      return "restore-main-store-missing";
    case "store-unavailable":
    case "existing-local-vault":
      return "restore-store-unavailable";
    case "restore-denied":
    case "restore-account-mismatch":
    case "backup-unavailable":
    case "backup-download-unavailable":
    case "restore-import-interrupted":
    case "backup-invalid":
      return "restore-provider-unavailable";
    case "native-recovery-phrase-unavailable":
    case "native-recovery-window-unavailable":
    case "native-recovery-window-unsupported":
    case "native-recovery-window-timeout":
    case "invalid-native-recovery-window-input":
    case "invalid-native-recovery-window-output":
      return "restore-native-unavailable";
    case "platform-unlock-authorization-failed":
    case "platform-unlock-cancelled":
    case "platform-unlock-config-error":
    case "platform-unlock-failed":
    case "platform-unlock-key-creation-failed":
    case "platform-unlock-response-invalid":
    case "platform-unlock-threading-invalid":
    case "platform-unlock-timeout":
    case "platform-unlock-unavailable":
    case "platform-unlock-unsupported-os":
    case "secure-enclave-unavailable":
    case "fresh-proof-required":
      return "restore-unlock-key-unavailable";
    case "invalid-vault-authority":
    case "recovery-phrase-unavailable":
    case "recovery-root-wrap-required":
    case "vault-backup-required":
    case "recovery-provider-seed-unavailable":
    case "device-binding-mismatch":
    case "account-binding-mismatch":
    case "vault-binding-mismatch":
    case "provider-portability-mismatch":
    case "provider-kind-mismatch":
      return "restore-vault-authority-invalid";
    case "recovery-phrase-restore-dismissed":
      return "restore-dismissed";
    case "provider-unavailable":
    case "local-unlock-required":
      return "restore-provider-unavailable";
    default:
      return "restore-provider-unavailable";
  }
};

const recoveryRestoreFailureMessage = (
  reason: RecoveryRestoreStatusDto["failureReason"]
): string => {
  switch (reason) {
    case "recovery-phrase-invalid":
      return "The Recovery Phrase you entered does not match.";
    case "recovery-phrase-incomplete":
      return "The Recovery Phrase you entered does not match.";
    case "recovery-phrase-rate-limited":
      return "Recovery is paused on this account for now. Try again in a few minutes.";
    case "restore-main-store-missing":
      return `Facets can't find your data on ${devicePlatform.thisDevice}. Restore from a backup or set up Facets again.`;
    case "restore-store-unavailable":
      return "Your data isn't available right now. Try again.";
    case "restore-native-unavailable":
      return "Recovery didn't finish. Try recovery again.";
    case "restore-unlock-key-unavailable":
      return `${devicePlatform.unlockMethod} wasn't confirmed. Try recovery again.`;
    case "restore-vault-authority-invalid":
      return `Facets found a problem with ${devicePlatform.thisDevice}'s recovery details. Unlock Facets, then try recovery again.`;
    case "restore-dismissed":
      return "Recovery was dismissed. No changes were made.";
    case "restore-account-link-required":
      return `Link your account to finish opening Facets on ${devicePlatform.thisDevice}.`;
    case "restore-provider-unavailable":
    default:
      return "Recovery isn't available right now. Try recovery again.";
  }
};
