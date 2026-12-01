import type { CaptureSurfaceScopeDto } from "@facets/contracts";

export interface SharedSurfaceQueryScope {
  context: string;
  spaceId?: string | null;
  sourceProjectId?: string | null;
}

export interface CapturePreviewQueryRequest {
  intent: "calendar" | "task" | "reminder";
  scope: CaptureSurfaceScopeDto;
  sourceText: string;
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

export const capturePreviewQueryKeys = {
  all: ["capture-preview"] as const,
  inactive: ["capture-preview-inactive"] as const,
  preview: (request: CapturePreviewQueryRequest) =>
    ["capture-preview", request] as const,
} as const;
