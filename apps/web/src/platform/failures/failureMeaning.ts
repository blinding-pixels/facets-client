import type { RefusalDispositionDto } from "@facets/contracts";

export type FailureFix = "retry" | "unlock" | "link-account" | "verify-email" | "buy-storage";

export interface FailureMeaning {
  readonly words: string;
  readonly fix?: FailureFix;
  readonly disposition: RefusalDispositionDto;
}

export const unreasonedFailure = (words: string): FailureMeaning => ({
  words,
  fix: "retry",
  disposition: "act",
});
