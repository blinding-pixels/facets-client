import type { QuerySearchContextDto } from "@facets/contracts";
import { useShellRuntime } from "../providers/ShellProvider";
import { SearchOverlay, useSearchOverlayRuntime } from "../../features/search";
import { closeSearchOverlay } from "./searchOverlayState";
import type { MatchedAppRoute } from "./routes";

interface RouterSearchOverlayProps {
  navigate: (href: string, options?: { replace?: boolean }) => void;
  route: MatchedAppRoute;
  searchOpen: boolean;
  setSearchOpen: (open: boolean) => void;
}

export const RouterSearchOverlay = ({
  navigate,
  route,
  searchOpen,
  setSearchOpen
}: RouterSearchOverlayProps) => {
  const { runSearch } = useShellRuntime();
  const runtime = useSearchOverlayRuntime({
    context: searchContextForRoute(route),
    open: searchOpen,
    runSearch,
  });

  if (!searchOpen) {
    return null;
  }

  return (
    <SearchOverlay
      id="shell-search-overlay"
      onSelectResult={(routePath) => navigate(routePath)}
      runtime={runtime}
      onClose={() => closeSearchOverlay(setSearchOpen)}
    />
  );
};

export const searchContextForRoute = (route: MatchedAppRoute): QuerySearchContextDto => {
  switch (route.kind) {
    case "project":
      return {
        routeKind: "project",
        spaceId: route.spaceId,
        sourceProjectId: route.projectId
      };
    case "space-redirect":
    case "space-overview":
    case "space-projects":
      return {
        routeKind: "space",
        spaceId: route.spaceId,
        sourceProjectId: null
      };
    case "root-redirect":
    case "home":
    case "spaces":
    case "not-found":
      return {
        routeKind: "home",
        spaceId: null,
        sourceProjectId: null
      };
  }
};
