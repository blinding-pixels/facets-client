export interface SharedSurfaceQueryScope {
  context: string;
  spaceId?: string | null;
  sourceProjectId?: string | null;
}

export const sharedSurfaceQueryKeys = {
  all: ["shared-surfaces"] as const,
  inactive: ["shared-surfaces-inactive"] as const,
  scope: (scope: SharedSurfaceQueryScope) =>
    [
      "shared-surfaces",
      {
        context: scope.context,
        spaceId: scope.spaceId ?? null,
        sourceProjectId: scope.sourceProjectId ?? null,
      },
    ] as const,
} as const;

export const operationalDayQueryKeys = {
  all: ["operational-day"] as const,
} as const;
