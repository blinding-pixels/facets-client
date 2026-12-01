import type {
  QuerySpacesReadModelResponseDto,
  ShellSpaceItem,
  SpacesReadModelSpaceDto
} from "@facets/contracts";

export const shellSpaceFromReadModel = (space: SpacesReadModelSpaceDto): ShellSpaceItem => ({
  id: space.spaceId,
  name: space.name,
  colorTone: space.colorTone,
  canDelete: space.canDelete,
  canPublish: space.canPublish,
  membershipStatus: space.membershipStatus,
  cloudCleanupStatus: space.cloudCleanupStatus ?? undefined
});

export const shellSpacesFromSnapshot = (snapshot: QuerySpacesReadModelResponseDto): ShellSpaceItem[] =>
  snapshot.spaces.map(shellSpaceFromReadModel);
