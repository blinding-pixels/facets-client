import type { SpaceRefusalReasonDto } from "@facets/contracts";
import { unreasonedFailure, type FailureMeaning } from "./failureMeaning";
import { spaceRefusalFailure } from "./spaceRefusalFailure";

const unconfirmedWords = {
  capture: "This capture couldn't be saved. Try again.",
  notification: "This notification couldn't be marked read. Try again.",
  thought: "This quick thought couldn't be dismissed. Try again.",
  membership: "This membership change couldn't be retried. Try again.",
  defaultSpace: "Facets could not remember this Space as your capture default.",
} as const;

export const unconfirmedCaptureShellFailure = (action: keyof typeof unconfirmedWords): FailureMeaning =>
  unreasonedFailure(unconfirmedWords[action]);

export const captureSubmitFailure = (reason: SpaceRefusalReasonDto | null | undefined): FailureMeaning =>
  reason ? spaceRefusalFailure(reason) : unconfirmedCaptureShellFailure("capture");

export const captureDefaultSpaceFailure = (reason: SpaceRefusalReasonDto): FailureMeaning =>
  reason === "unavailable" ? unconfirmedCaptureShellFailure("defaultSpace") : spaceRefusalFailure(reason);
