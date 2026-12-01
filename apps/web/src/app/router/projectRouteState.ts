import { useEffect, useMemo } from "react";
import {
  parseProjectSectionId,
  rewriteProjectRouteSearchParams,
  type ProjectSectionId
} from "../../features/spaces";
import { parseProjectRouteDocumentId, parseRouteFileId, parseRouteItemId } from "../../features/spaces/navigation";
import { useAppRouter } from "./AppRouterContext";

export interface ProjectRouteState {
  activeSurface: ProjectSectionId;
  activeDocumentId: string | null;
  activeFileId: string | null;
  activeItemId: string | null;
  setActiveSurface: (surface: ProjectSectionId) => void;
  setActiveDocumentId: (documentId: string | null) => void;
  setActiveFileId: (fileId: string | null) => void;
  setActiveItemId: (itemId: string | null) => void;
}

export const useProjectRouteState = (): ProjectRouteState => {
  const { location, replaceSearch } = useAppRouter();
  const searchParams = useMemo(() => new URLSearchParams(location.search), [location.search]);
  const activeSurface = parseProjectSectionId(searchParams.get("surface"));
  const activeDocumentId = activeSurface === "documents"
    ? parseProjectRouteDocumentId(searchParams.get("documentId"))
    : null;
  const activeFileId = activeSurface === "files" ? parseRouteFileId(searchParams.get("fileId")) : null;
  const activeItemId =
    activeSurface !== "documents" && activeSurface !== "files" ? parseRouteItemId(searchParams.get("itemId")) : null;
  const normalizedSearch = useMemo(
    () =>
      rewriteProjectRouteSearchParams(searchParams, {
        surface: activeSurface,
        documentId: activeDocumentId,
        fileId: activeFileId,
        itemId: activeItemId
      }),
    [activeDocumentId, activeFileId, activeItemId, activeSurface, searchParams]
  );

  useEffect(() => {
    if (normalizedSearch.toString() === searchParams.toString()) {
      return;
    }

    replaceSearch(normalizedSearch, { replace: true });
  }, [normalizedSearch, replaceSearch, searchParams]);

  return {
    activeSurface,
    activeDocumentId,
    activeFileId,
    activeItemId,
    setActiveSurface: (surface) => {
      replaceSearch(
        rewriteProjectRouteSearchParams(searchParams, {
          surface,
          documentId: activeDocumentId,
          fileId: activeFileId,
          itemId: activeItemId
        }),
        { replace: true }
      );
    },
    setActiveDocumentId: (documentId) => {
      replaceSearch(
        rewriteProjectRouteSearchParams(searchParams, {
          surface: "documents",
          documentId,
          fileId: null,
          itemId: null
        }),
        { replace: true }
      );
    },
    setActiveFileId: (fileId) => {
      replaceSearch(
        rewriteProjectRouteSearchParams(searchParams, {
          surface: "files",
          documentId: null,
          fileId,
          itemId: null
        }),
        { replace: true }
      );
    },
    setActiveItemId: (itemId) => {
      replaceSearch(
        rewriteProjectRouteSearchParams(searchParams, {
          surface: activeSurface,
          documentId: null,
          fileId: null,
          itemId
        }),
        { replace: true }
      );
    }
  };
};
