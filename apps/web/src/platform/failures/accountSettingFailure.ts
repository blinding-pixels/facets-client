import {
  accountSettingDeniedReasonDispositions,
  type AccountSettingDeniedReasonDto,
  type SetAccountSettingResponseDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { spaceRefusalFailure } from "./spaceRefusalFailure";

const accountSettingDeniedWords = {
  "value-kind-mismatch": "That value does not fit this setting.",
  "time-zone-unknown": "Facets does not know that time zone. Choose one from the list.",
  "time-of-day-invalid": "That time couldn't be saved. Enter a time like 07:30.",
  "weekdays-repeated": "Those days couldn't be saved. Choose each day once and leave at least one working day.",
  "minutes-out-of-range": "That length couldn't be saved. Choose a length between the limits shown.",
  "holiday-region-unknown": "Facets does not have holidays for that place. Choose one from the list.",
} satisfies Record<AccountSettingDeniedReasonDto, string>;

const accountSettingFixes: Partial<Record<AccountSettingDeniedReasonDto, FailureFix>> = {};

export const accountSettingFailure = (response?: SetAccountSettingResponseDto): FailureMeaning => {
  if (response?.denialReason) {
    const reason = response.denialReason;
    return {
      words: accountSettingDeniedWords[reason],
      fix: accountSettingFixes[reason],
      disposition: accountSettingDeniedReasonDispositions[reason],
    };
  }
  if (response?.unavailableReason) {
    return spaceRefusalFailure(response.unavailableReason);
  }
  return unreasonedFailure("Couldn't confirm this setting was saved. Try again.");
};
