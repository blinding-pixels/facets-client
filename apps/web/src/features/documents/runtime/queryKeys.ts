export const documentsQueryKeys = {
  all: ["documents"] as const,
  list: (spaceId: string, projectId: string) =>
    ["documents", "list", spaceId, projectId] as const,
  fileEmbed: (spaceId: string, fileId: string) =>
    ["documents", "file-embed", spaceId, fileId] as const,
} as const;
