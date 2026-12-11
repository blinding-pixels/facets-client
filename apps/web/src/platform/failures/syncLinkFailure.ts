import {
  syncLinkUnavailableReasonDispositions,
  type SyncLinkUnavailableReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const syncLinkWords = {
  "sync-link-url-untrusted": "Facets couldn't safely open this account link.",
  "external-browser-unavailable": `Facets couldn't open your browser. Check your default browser in ${devicePlatform.systemSettings}.`,
  "sync-link-service-unavailable": "Couldn't reach the account service. Check your connection and try again.",
  "sync-link-acknowledgement-invalid": "The account link wasn't accepted.",
  "sync-link-invalid": "The account link wasn't accepted.",
  "sync-link-stale": "Linking stopped because your account changed.",
  "sync-link-expired": "The account link expired. Start a new link.",
  "sync-link-challenge-missing": "The account link is no longer available. Start a new link.",
  "sync-link-conflict": `That account can't be linked to ${devicePlatform.thisDevice}.`,
  "sync-link-subject-mismatch": "That account doesn't match this link.",
  "local-unlock-required": "Unlock Facets to link your account.",
  "local-store-locked": "Unlock Facets to link your account.",
  "local-store-not-open": "Your account will be available when Facets finishes opening.",
  "local-onboarding-required": "Finish setting up Facets before linking your account.",
  "account-authority-required": `${devicePlatform.ThisDevice} can't link that account.`,
} satisfies Record<SyncLinkUnavailableReasonDto, string>;

const syncLinkFixes: Partial<Record<SyncLinkUnavailableReasonDto, FailureFix>> = {
  "sync-link-service-unavailable": "retry",
  "sync-link-expired": "retry",
  "sync-link-challenge-missing": "retry",
};

export const syncLinkFailure = (reason: SyncLinkUnavailableReasonDto | null | undefined): FailureMeaning =>
  reason == null ? unreasonedFailure("Couldn't link your account.") : {
    words: syncLinkWords[reason],
    fix: syncLinkFixes[reason],
    disposition: syncLinkUnavailableReasonDispositions[reason],
  };
