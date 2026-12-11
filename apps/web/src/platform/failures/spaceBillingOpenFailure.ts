import {
  openSpaceBillingUnavailableReasonDispositions,
  type OpenSpaceBillingUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const spaceBillingOpenWords = {
  "invalid-space-billing-request": "Billing couldn't open for this Space.",
  "account-link-required": "Link your Facets account before managing Space billing.",
  "owner-authority-required": "Only the Space owner can manage billing.",
  "external-browser-unavailable":
    `Facets couldn't open your browser. Check your default browser in ${devicePlatform.systemSettings}.`,
  "space-billing-unavailable": "Billing couldn't open for this Space.",
  "billing-url-untrusted": "Space billing is unavailable.",
  "billing-management-unavailable": "Space billing is unavailable.",
} satisfies Record<OpenSpaceBillingUnavailableReasonDto, string>;

const spaceBillingOpenFixes: Partial<Record<OpenSpaceBillingUnavailableReasonDto, FailureFix>> = {
  "invalid-space-billing-request": "retry",
  "space-billing-unavailable": "retry",
  "account-link-required": "link-account",
};

export const spaceBillingOpenFailure = (reason: OpenSpaceBillingUnavailableReasonDto): FailureMeaning => ({
  words: spaceBillingOpenWords[reason],
  fix: spaceBillingOpenFixes[reason],
  disposition: openSpaceBillingUnavailableReasonDispositions[reason],
});
