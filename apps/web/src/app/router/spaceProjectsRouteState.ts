import { useCallback, useMemo } from "react";
import { SPACE_PROJECT_CREATION_SEARCH_PARAM } from "../../features/spaces";
import { useAppRouter } from "./AppRouterContext";

export interface SpaceProjectsRouteState {
  createProjectRequested: boolean;
  clearCreateProjectRequest: () => void;
}

export const useSpaceProjectsRouteState = (): SpaceProjectsRouteState => {
  const { location, replaceSearch } = useAppRouter();
  const searchParams = useMemo(() => new URLSearchParams(location.search), [location.search]);
  const createProjectRequested = searchParams.get(SPACE_PROJECT_CREATION_SEARCH_PARAM) === "1";
  const clearCreateProjectRequest = useCallback(() => {
    if (!searchParams.has(SPACE_PROJECT_CREATION_SEARCH_PARAM)) {
      return;
    }

    const nextSearch = new URLSearchParams(searchParams);
    nextSearch.delete(SPACE_PROJECT_CREATION_SEARCH_PARAM);
    replaceSearch(nextSearch, { replace: true });
  }, [replaceSearch, searchParams]);

  return {
    clearCreateProjectRequest,
    createProjectRequested
  };
};
