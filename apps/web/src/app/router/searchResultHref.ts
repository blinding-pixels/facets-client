import {
  SEARCH_HOME_SURFACES,
  SEARCH_PROJECT_SURFACES,
  SEARCH_SPACE_OVERVIEW_SURFACES,
  type SearchHomeSurfaceDto,
  type SearchProjectSurfaceDto,
  type SearchResultTargetDto,
  type SearchSpaceOverviewSurfaceDto
} from "@facets/contracts";
import { rewriteHomeRouteSearchParams } from "../../features/home/navigation";
import {
  buildProjectHref,
  buildSpaceOverviewHref,
  rewriteProjectRouteSearchParams,
  rewriteSpaceOverviewRouteSearchParams
} from "../../features/spaces";

export const buildSearchResultHref = (target: SearchResultTargetDto): string | null => {
  switch (target.kind) {
    case "home-section": {
      if (!isHomeSurface(target.surface)) {
        return null;
      }
      const search = rewriteHomeRouteSearchParams(new URLSearchParams(), {
        itemId: target.itemId ?? null,
        overlay: null,
        section: target.surface
      });
      const query = search.toString();
      return query ? `/home?${query}` : "/home";
    }
    case "space-overview": {
      if (!isSpaceOverviewSurface(target.surface)) {
        return null;
      }
      if (target.surface === "files" && !target.fileId) {
        return null;
      }
      const baseHref = buildSpaceOverviewHref(target.spaceId);
      const search = rewriteSpaceOverviewRouteSearchParams(new URLSearchParams(), {
        fileId: target.surface === "files" ? target.fileId ?? null : null,
        itemId: target.itemId ?? null,
        surface: target.surface
      });
      const query = search.toString();
      return query ? `${baseHref}?${query}` : baseHref;
    }
    case "project-surface": {
      if (!isProjectSurface(target.surface)) {
        return null;
      }
      if (target.surface === "documents" && !target.documentId) {
        return null;
      }
      if (target.surface === "files" && !target.fileId) {
        return null;
      }
      const baseHref = buildProjectHref(target.spaceId, target.sourceProjectId);
      const itemId = target.surface === "documents" || target.surface === "files" ? null : target.itemId ?? null;
      const search = rewriteProjectRouteSearchParams(new URLSearchParams(), {
        surface: target.surface,
        documentId: target.documentId ?? null,
        fileId: target.fileId ?? null,
        itemId
      });
      const query = search.toString();
      return query ? `${baseHref}?${query}` : baseHref;
    }
  }
};

const isHomeSurface = (surface: string): surface is SearchHomeSurfaceDto =>
  SEARCH_HOME_SURFACES.some((candidate) => candidate === surface);

const isSpaceOverviewSurface = (
  surface: string
): surface is SearchSpaceOverviewSurfaceDto =>
  SEARCH_SPACE_OVERVIEW_SURFACES.some((candidate) => candidate === surface);

const isProjectSurface = (surface: string): surface is SearchProjectSurfaceDto =>
  SEARCH_PROJECT_SURFACES.some((candidate) => candidate === surface);
