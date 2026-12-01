import type {
  QuerySpacesReadModelResponseDto,
  SpacesReadModelProjectDto,
  SpacesReadModelSpaceDto
} from "@facets/contracts";

export const findSpace = (
  snapshot: QuerySpacesReadModelResponseDto,
  spaceId: string
): SpacesReadModelSpaceDto | null => snapshot.spaces.find((space) => space.spaceId === spaceId) ?? null;

export const listProjectsForSpace = (
  snapshot: Pick<QuerySpacesReadModelResponseDto, "projects">,
  spaceId: string
): SpacesReadModelProjectDto[] =>
  snapshot.projects
    .filter((project) => project.spaceId === spaceId)
    .sort((left, right) => left.visibleOrder - right.visibleOrder);
