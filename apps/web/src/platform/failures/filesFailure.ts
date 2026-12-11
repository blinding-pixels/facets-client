import {
  filesUnavailableReasonDispositions,
  type FilesActionStatusDto,
  type FilesUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const filesFailureWords = {
  locked: "Unlock Facets to access files.",
  deferred: "Files will appear once Facets finishes setting up this Space.",
  "picker-dismissed": "No file was chosen.",
  "materialization-required": `Download this file to ${devicePlatform.thisDevice} to open it.`,
  "too-large": "This file is too large to add.",
  "quota-denied": "This Space is out of file storage. Uploads wait and finish once there is room.",
  "upload-denied": "This upload was not allowed.",
  "delete-denied": "This delete was not allowed.",
  "provider-denied": "Facets couldn't complete that file action.",
  "cloud-denied": "Cloud storage didn't accept this file. Try again later.",
  "cloud-unavailable": "Cloud storage isn't available right now.",
  "original-uploading":
    "The original is still uploading from the device that added it. It will open once the upload finishes.",
  "space-closed": `This Space is closed, so only files already on ${devicePlatform.thisDevice} can be opened.`,
  unavailable: "Files aren't available right now.",
} satisfies Record<FilesUnavailableReasonDto, string>;

const filesFailureFixes: Partial<Record<FilesUnavailableReasonDto, FailureFix>> = {
  "quota-denied": "buy-storage",
  "provider-denied": "retry",
  "cloud-denied": "retry",
  unavailable: "retry",
};

export const filesUnavailableMeaning = (reason: FilesUnavailableReasonDto): FailureMeaning => ({
  words: filesFailureWords[reason],
  fix: filesFailureFixes[reason],
  disposition: filesUnavailableReasonDispositions[reason],
});

export const filesActionFailure = (
  status: Exclude<FilesActionStatusDto, "applied">,
  reason: FilesUnavailableReasonDto | null
): FailureMeaning => filesUnavailableMeaning(reason ?? status);
