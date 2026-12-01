import { useEffect, useMemo } from "react";
import type { ShellSectionId } from "@facets/contracts";
import {
  parseHomeOverlayId,
  parseHomeSectionId,
  rewriteHomeRouteSearchParams
} from "../../features/home/navigation";
import { parseRouteItemId } from "../../features/spaces";
import { useAppRouter } from "./AppRouterContext";
import { focusNextFrame } from "../../ui/deferredFocus";

export interface HomeRouteState {
  activeSection: ShellSectionId;
  activeItemId: string | null;
  isQuickThoughtsOpen: boolean;
  closeQuickThoughts: (options?: { restoreFocus?: boolean }) => void;
  openQuickThoughts: () => void;
  setActiveSection: (section: ShellSectionId) => void;
}

export const useHomeRouteState = (enabled = true): HomeRouteState => {
  const { location, replaceSearch } = useAppRouter();
  const searchParams = useMemo(() => new URLSearchParams(location.search), [location.search]);
  const activeSection = parseHomeSectionId(searchParams.get("surface"));
  const activeOverlay = parseHomeOverlayId(searchParams.get("overlay"));
  const activeItemId = parseRouteItemId(searchParams.get("itemId"));
  const normalizedSearch = useMemo(
    () =>
      rewriteHomeRouteSearchParams(searchParams, {
        itemId: activeItemId,
        overlay: activeOverlay,
        section: activeSection
      }),
    [activeItemId, activeOverlay, activeSection, searchParams]
  );

  useEffect(() => {
    if (!enabled) {
      return;
    }

    if (normalizedSearch.toString() === searchParams.toString()) {
      return;
    }

    replaceSearch(normalizedSearch, { replace: true });
  }, [enabled, normalizedSearch, replaceSearch, searchParams]);

  return {
    activeSection,
    activeItemId,
    isQuickThoughtsOpen: activeOverlay === "thoughts",
    closeQuickThoughts: (options) => {
      replaceSearch(
        rewriteHomeRouteSearchParams(searchParams, {
          overlay: null,
          itemId: activeItemId,
          section: activeSection
        }),
        { replace: true }
      );

      if (options?.restoreFocus === false) {
        return;
      }

      focusNextFrame(() => document.querySelector<HTMLElement>("[data-shell-quick-thoughts-trigger='true']"));
    },
    openQuickThoughts: () => {
      replaceSearch(
        rewriteHomeRouteSearchParams(searchParams, {
          overlay: "thoughts",
          itemId: activeItemId,
          section: activeSection
        }),
        { replace: true }
      );
    },
    setActiveSection: (section) => {
      replaceSearch(
        rewriteHomeRouteSearchParams(searchParams, {
          overlay: activeOverlay,
          itemId: activeItemId,
          section
        }),
        { replace: true }
      );
    }
  };
};
