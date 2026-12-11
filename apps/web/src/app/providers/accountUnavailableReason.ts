import { devicePlatform } from "../../platform/shell";

export const formatAccountUnavailableReason = (reason?: string | null): string => {
  switch (reason) {
    case "local-account-bootstrap-exists":
      return "Facets already has a local data setup in progress. Finish it or reset the local data before starting a new one.";
    case "local-store-keychain-secret-missing":
      return `Facets found your data on ${devicePlatform.thisDevice}, but ${devicePlatform.thisDevice} doesn't have the key that opens it. This usually means it was moved here from ${devicePlatform.anotherDevice}.`;
    case "local-store-keychain-secret-mismatch":
      return `Facets found your data on ${devicePlatform.thisDevice}, but ${devicePlatform.secureStorage} holds the key for different Facets data. This usually means it was moved here from ${devicePlatform.anotherDevice}.`;
    case "local-store-pair-inconsistent":
      return `Part of the Facets data on ${devicePlatform.thisDevice} is missing, so Facets can't open the rest. This usually means only part of it was copied here.`;
    case "local-vault-openable":
      return "Facets can open your data now.";
    case "local-store-open-failed":
      return `Facets could not open the existing local data with the current ${devicePlatform.keychainSecret}.`;
    case "local-store-device-locked":
      return `Unlock ${devicePlatform.yourDevice} to open Facets.`;
    case "local-store-keychain-unavailable":
      return `Facets could not access the ${devicePlatform.keychainSecret} for the local data.`;
    case "provider-unavailable":
      return "Your data isn't available right now. Try again.";
    case "secure-enclave-unavailable":
      return devicePlatform.hardwareRequirement;
    case "platform-unlock-unsupported-os":
      return devicePlatform.osVersionRequirement;
    case "platform-unlock-unavailable":
      return `Unlocking on ${devicePlatform.thisDevice} isn't available right now. Try again.`;
    case "platform-unlock-config-error":
    case "platform-unlock-threading-invalid":
    case "platform-unlock-response-invalid":
    case "platform-unlock-staging-unavailable":
    case "platform-unlock-failed":
      return `Facets couldn't use ${devicePlatform.thisDevice}'s unlock key. Try again.`;
    case "platform-unlock-cancelled":
    case "platform-unlock-authorization-failed":
      return `${devicePlatform.unlockMethod} wasn't confirmed. Try again.`;
    case "platform-unlock-timeout":
      return "The unlock prompt timed out. Try again.";
    case "platform-unlock-key-creation-failed":
    case "platform-unlock-key-required":
      return `Facets couldn't set up unlocking on ${devicePlatform.thisDevice}. Try again.`;
    case "platform-unlock-key-not-found":
    case "unlock-key-binding-mismatch":
    case "platform-unlock-proof-mismatch":
      return `${devicePlatform.ThisDevice}'s unlock key doesn't match your data. Use your recovery phrase to open it here.`;
    case "fresh-proof-required":
      return `Confirm with ${devicePlatform.unlockMethod} to continue.`;
    case "NoAccountForUnlockKey":
      return "Create the local account details before setting up unlocking.";
    case "InvalidBootstrapStateForUnlockKey":
      return "Unlock setup isn't valid for the current onboarding step.";
    default:
      return "Account action is unavailable.";
  }
};
