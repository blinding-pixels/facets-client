import {
  documentMarkdownUnavailableReasonDispositions,
  type DocumentMarkdownUnavailableReasonDto,
} from "@facets/contracts";
import type { FailureFix, FailureMeaning } from "./failureMeaning";

const documentMarkdownWords = {
  "authority-unavailable": "Markdown files aren't available while Facets is locked or closing. Unlock Facets and try again.",
  "unsupported-file-type": "This file couldn't be used. Choose a Markdown file name ending in .md or .markdown.",
  "file-too-large": "This file is too large to import. Choose a smaller file.",
  "read-failed": "This file couldn't be read. Choose a readable Markdown file.",
  "write-failed": "This file couldn't be saved there. Choose another folder.",
  "attachments-incomplete": "The document was exported, but some attached files weren't saved. Choose another folder and try again.",
} satisfies Record<DocumentMarkdownUnavailableReasonDto, string>;

const documentMarkdownFixes: Partial<Record<DocumentMarkdownUnavailableReasonDto, FailureFix>> = {
  "authority-unavailable": "retry",
  "unsupported-file-type": "retry",
  "file-too-large": "retry",
  "read-failed": "retry",
  "write-failed": "retry",
  "attachments-incomplete": "retry",
};

export const documentMarkdownFailure = (reason: DocumentMarkdownUnavailableReasonDto): FailureMeaning => ({
  words: documentMarkdownWords[reason],
  fix: documentMarkdownFixes[reason],
  disposition: documentMarkdownUnavailableReasonDispositions[reason],
});
