import { useEffect, useMemo } from "react";
import {
  parseSpaceOverviewSurfaceId,
  parseRouteFileId,
  parseRouteItemId,
  rewriteSpaceOverviewRouteSearchParams,
  type SpaceOverviewSurfaceId
} from "../../features/spaces";
import { useAppRouter } from "./AppRouterContext";

export interface SpaceOverviewRouteState {
  activeSurface: SpaceOverviewSurfaceId;
  activeFileId: string | null;
  activeItemId: string | null;
  setActiveFileId: (fileId: string | null) => void;
  setActiveSurface: (surface: SpaceOverviewSurfaceId) => void;
}

export const useSpaceOverviewRouteState = (): SpaceOverviewRouteState => {
  const { location, replaceSearch } = useAppRouter();
  const searchParams = useMemo(() => new URLSearchParams(location.search), [location.search]);
  const activeSurface = parseSpaceOverviewSurfaceId(searchParams.get("surface"));
  const activeFileId = activeSurface === "files" ? parseRouteFileId(searchParams.get("fileId")) : null;
  const activeItemId = activeSurface !== "files" ? parseRouteItemId(searchParams.get("itemId")) : null;
  const normalizedSearch = useMemo(
    () =>
      rewriteSpaceOverviewRouteSearchParams(searchParams, {
        fileId: activeFileId,
        itemId: activeItemId,
        surface: activeSurface
      }),
    [activeFileId, activeItemId, activeSurface, searchParams]
  );

  useEffect(() => {
    if (normalizedSearch.toString() === searchParams.toString()) {
      return;
    }

    replaceSearch(normalizedSearch, { replace: true });
  }, [normalizedSearch, replaceSearch, searchParams]);

  return {
    activeSurface,
    activeFileId,
    activeItemId,
    setActiveFileId: (fileId) => {
      replaceSearch(
        rewriteSpaceOverviewRouteSearchParams(searchParams, {
          fileId,
          itemId: null,
          surface: "files"
        }),
        { replace: true }
      );
    },
    setActiveSurface: (surface) => {
      replaceSearch(
        rewriteSpaceOverviewRouteSearchParams(searchParams, {
          fileId: activeFileId,
          itemId: activeItemId,
          surface
        }),
        {
          replace: true
        }
      );
    }
  };
};
