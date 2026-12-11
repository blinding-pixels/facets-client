import {
  relayUnavailableReasonDispositions,
  type RelayUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const relayFailureWords = {
  "facets-relay-url-not-configured": `Sync isn't available on ${devicePlatform.thisDevice}.`,
  "local-unlock-required": "Facets is locked. Unlock it to sync.",
  "account-binding-required": "Link your Facets account to sync.",
  "account-verification-required": "Verify your email to sync.",
  "workspace-grant-required": "Connecting…",
  "runtime-material-required": "Connecting…",
  "sync-reconnecting": "Waiting to connect",
  "runtime-paused": "Sync paused",
  "sync-service-disabled": "Sync off",
  "sync-service-stopped": "Waiting to connect",
  "sync-service-error": "Not syncing",
  "app-update-required": "Update Facets to keep syncing",
} satisfies Record<RelayUnavailableReasonDto, string>;

const relayFailureFixes: Partial<Record<RelayUnavailableReasonDto, FailureFix>> = {
  "local-unlock-required": "unlock",
  "account-binding-required": "link-account",
  "account-verification-required": "verify-email",
};

export const relayUnavailableFailure = (reason: RelayUnavailableReasonDto): FailureMeaning => ({
  words: relayFailureWords[reason],
  fix: relayFailureFixes[reason],
  disposition: relayUnavailableReasonDispositions[reason],
});
