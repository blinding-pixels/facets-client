import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { QuerySearchContextDto } from "@facets/contracts";
import { devicePlatform } from "../../platform/shell";
import { searchQueryKeys } from "./queryKeys";

export type SearchOverlayPhase = "empty" | "loading" | "ready" | "unavailable";

export interface SearchOverlaySnippet {
  text: string;
  matchedRanges: Array<{
    start: number;
    end: number;
  }>;
  source: "title" | "body";
}

export interface SearchOverlayResult {
  id: string;
  kind: "space" | "project" | "document" | "task" | "event" | "reminder" | "thought" | "file";
  routePath: string;
  snippet: SearchOverlaySnippet | null;
  subtitle: string | null;
  title: string;
}

export interface SearchOverlayRuntime {
  phase: SearchOverlayPhase;
  query: string;
  results: SearchOverlayResult[];
  setQuery: (query: string) => void;
  unavailableMessage: string | null;
}

interface UseSearchOverlayRuntimeOptions {
  open: boolean;
  context?: QuerySearchContextDto | null;
  runSearch: (query: string, context?: QuerySearchContextDto | null) => Promise<SearchOverlayResult[]>;
}

export const useSearchOverlayRuntime = ({
  open,
  context,
  runSearch,
}: UseSearchOverlayRuntimeOptions): SearchOverlayRuntime => {
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const queryClient = useQueryClient();
  const normalizedQuery = query.trim();
  const contextKey = JSON.stringify(context ?? null);

  useEffect(() => {
    if (!open || !normalizedQuery) {
      setDebouncedQuery("");
      return;
    }

    const timeoutId = window.setTimeout(() => {
      setDebouncedQuery(normalizedQuery);
    }, 120);

    return () => {
      window.clearTimeout(timeoutId);
    };
  }, [contextKey, normalizedQuery, open]);

  useEffect(() => {
    if (open) {
      return;
    }

    setQuery("");
    setDebouncedQuery("");
    queryClient.removeQueries({ queryKey: searchQueryKeys.all });
  }, [open, queryClient]);

  const searchQuery = useQuery({
    enabled: Boolean(open && debouncedQuery && normalizedQuery === debouncedQuery),
    gcTime: 0,
    queryFn: () => runSearch(debouncedQuery, context ?? null),
    queryKey:
      open && debouncedQuery
        ? searchQueryKeys.results({
            context: context ?? null,
            query: debouncedQuery,
          })
        : (["search-inactive"] as const),
  });

  const phase: SearchOverlayPhase = !open || !normalizedQuery
    ? "empty"
    : normalizedQuery !== debouncedQuery || (searchQuery.isFetching && searchQuery.data === undefined)
      ? "loading"
      : searchQuery.isError && searchQuery.data === undefined
        ? "unavailable"
        : "ready";

  return {
    phase,
    query,
    results: open && normalizedQuery === debouncedQuery ? searchQuery.data ?? [] : [],
    setQuery,
    unavailableMessage: searchQuery.error ? searchUnavailableMessage(searchQuery.error) : null,
  };
};

export const searchUnavailableMessage = (error: unknown): string => {
  const reason =
    typeof error === "object" && error !== null && "reason" in error
      ? (error as { reason?: unknown }).reason
      : null;

  switch (reason) {
    case "local-store-locked":
      return "Unlock Facets to search.";
    case "grant-missing":
      return "Search will be ready once Facets finishes setting up.";
    case "grant-revoked":
      return `Search is off because access on ${devicePlatform.thisDevice} was removed.`;
    case "store-unavailable":
      return "Search can't read your data right now. Try again.";
    case "provider-unavailable":
      return "Search isn't available right now.";
    case "local-store-not-open":
      return "Search will be ready once Facets finishes opening.";
    default:
      return "Search isn't available right now.";
  }
};
