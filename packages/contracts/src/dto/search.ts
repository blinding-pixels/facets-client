export type {
  QuerySearchContextDto,
  QuerySearchRequestDto,
  QuerySearchResponseDto,
  SearchResultDto,
  SearchResultSnippetDto,
  SearchResultSnippetRangeDto,
  SearchResultTargetDto
} from "../generated/shell-search";

export const FACETS_SEARCH_COMMANDS = {
  query: "facets_search_query"
} as const;

export const SEARCH_ENTITY_KINDS = [
  "space",
  "project",
  "task",
  "event",
  "reminder",
  "thought",
  "document",
  "file"
] as const;

export type SearchEntityKindDto = (typeof SEARCH_ENTITY_KINDS)[number];

export const SEARCH_HOME_SURFACES = ["hub", "calendar", "tasks", "reminders", "timeline"] as const;
export const SEARCH_SPACE_OVERVIEW_SURFACES = ["hub", "timeline", "calendar", "tasks", "reminders", "files"] as const;
export const SEARCH_PROJECT_SURFACES = [
  "project-hub",
  "documents",
  "calendar",
  "tasks",
  "reminders",
  "files"
] as const;

export type SearchHomeSurfaceDto = (typeof SEARCH_HOME_SURFACES)[number];
export type SearchSpaceOverviewSurfaceDto = (typeof SEARCH_SPACE_OVERVIEW_SURFACES)[number];
export type SearchProjectSurfaceDto = (typeof SEARCH_PROJECT_SURFACES)[number];
export type SearchProjectAttachmentSurfaceDto = Extract<SearchProjectSurfaceDto, "documents" | "files">;
export type SearchProjectNonAttachmentSurfaceDto = Exclude<
  SearchProjectSurfaceDto,
  SearchProjectAttachmentSurfaceDto
>;

export const FILE_SEARCH_PROJECTION_VERSION = 1;
export type FileSearchProjectionVersionDto = typeof FILE_SEARCH_PROJECTION_VERSION;

export const SEARCH_CONTEXT_ROUTE_KINDS = ["home", "space", "project"] as const;
export type SearchContextRouteKindDto = (typeof SEARCH_CONTEXT_ROUTE_KINDS)[number];
