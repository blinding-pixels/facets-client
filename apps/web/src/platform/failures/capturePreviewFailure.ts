import {
  capturePreviewUnavailableReasonDispositions,
  type CapturePreviewUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureMeaning } from "./failureMeaning";

const capturePreviewWords = {
  "capture-text-required": "Type something to preview it.",
  "capture-preview-unavailable": "Preview unavailable",
} satisfies Record<CapturePreviewUnavailableReasonDto, string>;

export const capturePreviewFailure = (reason: CapturePreviewUnavailableReasonDto): FailureMeaning => ({
  words: capturePreviewWords[reason],
  disposition: capturePreviewUnavailableReasonDispositions[reason],
});
