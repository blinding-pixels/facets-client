import type {
  ProjectRouteSectionTargetId,
  ProjectSectionId,
  SpaceOverviewSurfaceId,
  SurfaceTab
} from "./types";

export const SPACE_OVERVIEW_SURFACE_TABS: SurfaceTab<SpaceOverviewSurfaceId>[] = [
  { id: "hub", label: "Hub" },
  { id: "timeline", label: "Timeline" },
  { id: "calendar", label: "Calendar" },
  { id: "tasks", label: "Tasks" },
  { id: "reminders", label: "Reminders" },
  { id: "files", label: "Files" }
];

export const PROJECT_SECTION_TABS: SurfaceTab<ProjectSectionId>[] = [
  { id: "project-hub", label: "Project Hub" },
  { id: "documents", label: "Documents" },
  { id: "calendar", label: "Calendar" },
  { id: "tasks", label: "Tasks" },
  { id: "reminders", label: "Reminders" },
  { id: "files", label: "Files" }
];

export const PROJECT_ROUTE_SECTION_TARGETS: SurfaceTab<ProjectRouteSectionTargetId>[] = [
  { id: "project-hub", label: "Project Hub" },
  { id: "documents", label: "Documents" },
  { id: "calendar", label: "Calendar" },
  { id: "tasks", label: "Tasks" },
  { id: "reminders", label: "Reminders" },
  { id: "files", label: "Files" }
];

const projectSectionIds = new Set<ProjectSectionId>(PROJECT_SECTION_TABS.map((tab) => tab.id));
const spaceOverviewSurfaceIds = new Set<SpaceOverviewSurfaceId>(SPACE_OVERVIEW_SURFACE_TABS.map((tab) => tab.id));
export const MAX_ROUTE_STATE_IDENTIFIER_LENGTH = 256;
export const SPACE_PROJECT_CREATION_SEARCH_PARAM = "createProject";

const encodeSpaceRouteSegment = (value: string): string => encodeURIComponent(value);
const normalizeProjectRouteDocumentId = (value: string | null | undefined): string | null => {
  if (typeof value !== "string") {
    return null;
  }

  const trimmed = value.trim();
  return normalizeRouteIdentifier(trimmed);
};
const normalizeProjectRouteFileId = (value: string | null | undefined): string | null => {
  if (typeof value !== "string") {
    return null;
  }

  const trimmed = value.trim();
  return normalizeRouteIdentifier(trimmed);
};
const normalizeRouteItemId = (value: string | null | undefined): string | null => {
  if (typeof value !== "string") {
    return null;
  }

  const trimmed = value.trim();
  return normalizeRouteIdentifier(trimmed);
};

const normalizeRouteIdentifier = (value: string): string | null =>
  value.length > 0 && value.length <= MAX_ROUTE_STATE_IDENTIFIER_LENGTH ? value : null;

export const parseRouteFileId = (value: string | null): string | null =>
  normalizeProjectRouteFileId(value);

export const parseRouteItemId = (value: string | null): string | null =>
  normalizeRouteItemId(value);

export const buildSpaceOverviewHref = (spaceId: string): string =>
  `/spaces/${encodeSpaceRouteSegment(spaceId)}/overview`;

export const buildSpaceProjectsHref = (spaceId: string): string =>
  `/spaces/${encodeSpaceRouteSegment(spaceId)}/projects`;

export const buildProjectCreationHref = (spaceId: string): string =>
  `${buildSpaceProjectsHref(spaceId)}?${SPACE_PROJECT_CREATION_SEARCH_PARAM}=1`;

export const buildProjectHref = (spaceId: string, sourceProjectId: string): string =>
  `/spaces/${encodeSpaceRouteSegment(spaceId)}/projects/${encodeSpaceRouteSegment(sourceProjectId)}`;

export const parseProjectSectionId = (value: string | null): ProjectSectionId => {
  if (value && projectSectionIds.has(value as ProjectSectionId)) {
    return value as ProjectSectionId;
  }

  return "project-hub";
};

export const parseSpaceOverviewSurfaceId = (value: string | null): SpaceOverviewSurfaceId => {
  if (value && spaceOverviewSurfaceIds.has(value as SpaceOverviewSurfaceId)) {
    return value as SpaceOverviewSurfaceId;
  }

  return "hub";
};

export const parseProjectRouteDocumentId = (value: string | null): string | null =>
  normalizeProjectRouteDocumentId(value);

export const rewriteProjectRouteSearchParams = (
  current: URLSearchParams,
  options: {
    surface: ProjectSectionId;
    documentId?: string | null;
    fileId?: string | null;
    itemId?: string | null;
  }
): URLSearchParams => {
  const next = new URLSearchParams(current);

  if (options.surface === "project-hub") {
    next.delete("surface");
  } else {
    next.set("surface", options.surface);
  }

  if (options.surface === "documents") {
    const documentId = normalizeProjectRouteDocumentId(options.documentId);
    if (documentId) {
      next.set("documentId", documentId);
    } else {
      next.delete("documentId");
    }
  } else {
    next.delete("documentId");
  }

  if (options.surface === "files") {
    const fileId = normalizeProjectRouteFileId(options.fileId);
    if (fileId) {
      next.set("fileId", fileId);
    } else {
      next.delete("fileId");
    }
  } else {
    next.delete("fileId");
  }

  if (options.surface !== "documents" && options.surface !== "files") {
    const itemId = normalizeRouteItemId(options.itemId);
    if (itemId) {
      next.set("itemId", itemId);
    } else {
      next.delete("itemId");
    }
  } else {
    next.delete("itemId");
  }

  return next;
};

export const rewriteSpaceOverviewRouteSearchParams = (
  current: URLSearchParams,
  options: {
    fileId?: string | null;
    itemId?: string | null;
    surface: SpaceOverviewSurfaceId;
  }
): URLSearchParams => {
  const next = new URLSearchParams(current);

  if (options.surface === "hub") {
    next.delete("surface");
  } else {
    next.set("surface", options.surface);
  }

  if (options.surface === "files") {
    const fileId = normalizeProjectRouteFileId(options.fileId);
    if (fileId) {
      next.set("fileId", fileId);
    } else {
      next.delete("fileId");
    }
    next.delete("itemId");
  } else {
    const itemId = normalizeRouteItemId(options.itemId);
    if (itemId) {
      next.set("itemId", itemId);
    } else {
      next.delete("itemId");
    }
    next.delete("fileId");
  }

  return next;
};
