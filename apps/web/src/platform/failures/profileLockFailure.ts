import {
  profileLockUnavailableReasonDispositions,
  type ProfileLockUnavailableReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";

const profileLockWords = {
  "runtime-busy": "Couldn't confirm Facets is locked. Try again.",
  "lock-unavailable": "Facets couldn't confirm it is locked.",
} satisfies Record<ProfileLockUnavailableReasonDto, string>;

const profileLockFixes: Partial<Record<ProfileLockUnavailableReasonDto, FailureFix>> = {
  "runtime-busy": "retry",
};

const isProfileLockReason = (reason: string | null | undefined): reason is ProfileLockUnavailableReasonDto =>
  reason != null && Object.hasOwn(profileLockUnavailableReasonDispositions, reason);

export const profileLockFailure = (reason?: string | null): FailureMeaning =>
  !isProfileLockReason(reason) ? unreasonedFailure("Couldn't confirm Facets is locked. Try again.") : {
    words: profileLockWords[reason],
    fix: profileLockFixes[reason],
    disposition: profileLockUnavailableReasonDispositions[reason],
  };
