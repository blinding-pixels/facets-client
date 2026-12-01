export const spacesQueryKeys = {
  all: ["spaces"] as const,
  readModels: ["spaces", "read-model"] as const,
  detail: (spaceId: string) => ["spaces", "read-model", "detail", spaceId] as const,
  pendingInvites: ["spaces", "pending-invites"] as const,
  ownMemberReturns: ["spaces", "own-member-returns"] as const,
  storage: (spaceId: string) => ["spaces", "storage", spaceId] as const,
} as const;
