export interface SearchQueryScope {
  context?: unknown;
  query: string;
}

export const searchQueryKeys = {
  all: ["search"] as const,
  results: (scope: SearchQueryScope) =>
    [
      "search",
      {
        context: scope.context ?? null,
        query: scope.query.trim(),
      },
    ] as const,
} as const;
