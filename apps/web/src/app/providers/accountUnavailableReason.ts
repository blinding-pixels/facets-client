export const formatAccountUnavailableReason = (reason?: string | null): string => {
  switch (reason) {
    case "local-account-bootstrap-exists":
      return "Facets already has a local data setup in progress. Finish it or reset the local data before starting a new one.";
    case "local-store-keychain-secret-missing":
      return "Facets found your data on this Mac, but this Mac doesn't have the key that opens it. This usually means it was moved here from another Mac.";
    case "local-store-keychain-secret-mismatch":
      return "Facets found your data on this Mac, but this Mac's keychain holds the key for different Facets data. This usually means it was moved here from another Mac.";
    case "local-store-pair-inconsistent":
      return "Part of the Facets data on this Mac is missing, so Facets can't open the rest. This usually means only part of it was copied here.";
    case "local-vault-openable":
      return "Facets can open your data now.";
    case "local-store-open-failed":
      return "Facets could not open the existing local data with the current keychain secret.";
    case "local-store-device-locked":
      return "Unlock your Mac to open Facets.";
    case "local-store-keychain-unavailable":
      return "Facets could not access the keychain secret for the local data.";
    case "provider-unavailable":
      return "Your data isn't available right now. Try again.";
    case "secure-enclave-unavailable":
      return "Facets needs a Mac with Apple silicon or Touch ID. This Mac can't protect the key that opens your data, so Facets won't open here.";
    case "platform-unlock-unsupported-os":
      return "Facets needs macOS 15 or later.";
    case "platform-unlock-unavailable":
      return "Unlocking on this Mac isn't available right now. Try again.";
    case "platform-unlock-config-error":
    case "platform-unlock-threading-invalid":
    case "platform-unlock-response-invalid":
    case "platform-unlock-staging-unavailable":
    case "platform-unlock-failed":
      return "Facets couldn't use this Mac's unlock key. Try again.";
    case "platform-unlock-cancelled":
    case "platform-unlock-authorization-failed":
      return "Touch ID or your password wasn't confirmed. Try again.";
    case "platform-unlock-timeout":
      return "The unlock prompt timed out. Try again.";
    case "platform-unlock-key-creation-failed":
    case "platform-unlock-key-required":
      return "Facets couldn't set up unlocking on this Mac. Try again.";
    case "platform-unlock-key-not-found":
    case "unlock-key-binding-mismatch":
    case "platform-unlock-proof-mismatch":
      return "This Mac's unlock key doesn't match your data. Use your recovery phrase to open it here.";
    case "fresh-proof-required":
      return "Confirm with Touch ID or your password to continue.";
    case "NoAccountForUnlockKey":
      return "Create the local account details before setting up unlocking.";
    case "InvalidBootstrapStateForUnlockKey":
      return "Unlock setup isn't valid for the current onboarding step.";
    default:
      return "Account action is unavailable.";
  }
};
