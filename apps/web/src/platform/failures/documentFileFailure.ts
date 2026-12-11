import {
  documentFileUnavailableReasonDispositions,
  type DocumentFileUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";

export type DocumentFileFormat = "markdown" | "pdf" | "word";

const fileNameEndings: Record<DocumentFileFormat, string> = {
  markdown: "a Markdown file name ending in .md or .markdown",
  pdf: "a file name ending in .pdf",
  word: "a file name ending in .docx",
};

const documentFileWords = (
  reason: DocumentFileUnavailableReasonDto,
  format: DocumentFileFormat
): string => {
  switch (reason) {
    case "authority-unavailable":
      return "Documents can't be imported or exported while Facets is locked or closing. Unlock Facets and try again.";
    case "unsupported-file-type":
      return `This file couldn't be used. Choose ${fileNameEndings[format]}.`;
    case "file-too-large":
      return "This file is too large to import. Choose a smaller file.";
    case "read-failed":
      return "This file couldn't be read. Choose a readable Markdown file.";
    case "write-failed":
      return "This file couldn't be saved there. Choose another folder.";
    case "attachments-incomplete":
      return format === "markdown"
        ? "The document was exported, but some attached files weren't saved. Choose another folder and try again."
        : "The document was exported, but some images couldn't be included. Try again.";
    case "print-failed":
      return "Facets couldn't make the PDF. Try again.";
  }
};

const documentFileFixes: Partial<Record<DocumentFileUnavailableReasonDto, FailureFix>> = {
  "authority-unavailable": "retry",
  "unsupported-file-type": "retry",
  "file-too-large": "retry",
  "read-failed": "retry",
  "write-failed": "retry",
  "attachments-incomplete": "retry",
  "print-failed": "retry",
};

export const documentFileFailure = (
  reason: DocumentFileUnavailableReasonDto,
  format: DocumentFileFormat = "markdown"
): FailureMeaning => ({
  words: documentFileWords(reason, format),
  fix: documentFileFixes[reason],
  disposition: documentFileUnavailableReasonDispositions[reason],
});
