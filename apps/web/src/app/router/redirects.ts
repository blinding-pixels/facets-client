import type { MatchedAppRoute } from "./routes";
import { encodePathSegment } from "./routes";

export const buildCanonicalHref = (route: MatchedAppRoute, search: string, hash: string): string => {
  const pathname = canonicalPathnameForRoute(route);
  return `${pathname}${search}${hash}`;
};

export const canonicalPathnameForRoute = (route: MatchedAppRoute): string => {
  switch (route.kind) {
    case "root-redirect":
      return "/home";
    case "home":
      return "/home";
    case "spaces":
      return "/spaces";
    case "space-redirect":
    case "space-overview":
      return `/spaces/${encodePathSegment(route.spaceId)}/overview`;
    case "space-projects":
      return `/spaces/${encodePathSegment(route.spaceId)}/projects`;
    case "project":
      return `/spaces/${encodePathSegment(route.spaceId)}/projects/${encodePathSegment(route.projectId)}`;
    case "not-found":
      return route.pathname;
  }
};
