import type { MatchedAppRoute } from "./routes";

export interface RouterLocation {
  hash: string;
  href: string;
  pathname: string;
  search: string;
}

export interface AppRouterContextValue {
  location: RouterLocation;
  navigate: (href: string, options?: { replace?: boolean }) => void;
  replaceSearch: (search: URLSearchParams | string, options?: { replace?: boolean }) => void;
  route: MatchedAppRoute;
  routeAnnouncement: string;
  routePathname: string;
}
