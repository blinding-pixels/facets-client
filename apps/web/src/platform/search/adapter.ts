import type {
  QuerySearchRequestDto,
  QuerySearchResponseDto
} from "@facets/contracts";
import { FACETS_SEARCH_COMMANDS } from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";
import { PublicFailureError } from "../ipc/publicFailure";

export type SearchUnavailableReason =
  | "local-store-locked"
  | "grant-missing"
  | "grant-revoked"
  | "provider-unavailable"
  | "store-unavailable"
  | "local-store-not-open"
  | "search-unavailable";

export class SearchUnavailableError extends Error {
  readonly reason: SearchUnavailableReason;

  constructor(reason: SearchUnavailableReason) {
    super(reason);
    this.name = "SearchUnavailableError";
    this.reason = reason;
  }
}

export interface SearchAdapter {
  query: (request: QuerySearchRequestDto) => Promise<QuerySearchResponseDto>;
}

export const createSearchAdapter = (ipc: FacetsIpcTransport): SearchAdapter => ({
  query: async (request) => {
    try {
      return await ipc.send(FACETS_SEARCH_COMMANDS.query, { request });
    } catch (error) {
      if (error instanceof PublicFailureError) {
        throw error;
      }
      throw new SearchUnavailableError(searchUnavailableReasonFromError(error));
    }
  }
});

export const searchUnavailableReasonFromError = (error: unknown): SearchUnavailableReason => {
  const reason =
    typeof error === "object" && error !== null && "reason" in error
      ? (error as { reason?: unknown }).reason
      : null;

  switch (reason) {
    case "local-store-locked":
    case "grant-missing":
    case "grant-revoked":
    case "provider-unavailable":
    case "store-unavailable":
    case "local-store-not-open":
      return reason;
    default:
      return "search-unavailable";
  }
};
