export const filesQueryKeys = {
  all: ["files"] as const,
  lists: ["files", "list"] as const,
  list: (
    scope: "space" | "project",
    spaceId: string,
    projectId: string | null,
  ) => ["files", "list", scope, spaceId, projectId] as const,
  previewDecision: (
    spaceId: string,
    projectId: string | null,
    fileId: string,
  ) => ["files", "preview-decision", spaceId, projectId, fileId] as const,
  spaceStorage: (spaceId: string) => ["files", "space-storage", spaceId] as const,
} as const;
