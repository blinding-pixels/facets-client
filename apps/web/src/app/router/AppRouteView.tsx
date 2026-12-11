import { useCallback, useEffect, useState } from "react";
import type { ShellContextKind } from "@facets/contracts";
import { AppShell } from "../shell";
import { NotFoundShellState } from "../shell/states/NotFoundShellState";
import { SpaceJoiningShellState } from "../shell/states/SpaceJoiningShellState";
import { HomeRouteView } from "./HomeRouteView";
import { ProjectRouteView } from "./ProjectRouteView";
import { SpaceProjectsRouteView } from "./SpaceProjectsRouteView";
import { SpaceOverviewRouteView } from "./SpaceOverviewRouteView";
import { SpacesRouteView } from "./SpacesRouteView";
import { useHomeRouteState } from "./homeRouteState";
import type { DeleteSpaceRequestTarget } from "../../features/spaces";
import { SpaceMembersSource } from "../../features/shared-surfaces";
import { useSpaceMembers } from "../../features/spaces/runtime/queries";
import type { MatchedAppRoute } from "./routes";
import type { RouterShellProps } from "./useRouterShellProps";

interface AppRouteViewProps {
  navigate: (href: string, options?: { replace?: boolean }) => void;
  onLikelySpaceChange: (spaceId: string | null) => void;
  onRequestDeleteSpace: (space: DeleteSpaceRequestTarget, invoker?: HTMLElement | null) => void;
  route: MatchedAppRoute;
  setSearchOpen: (open: boolean) => void;
  shellProps: RouterShellProps;
}

export const AppRouteView = ({
  navigate,
  onLikelySpaceChange,
  onRequestDeleteSpace,
  route,
  setSearchOpen,
  shellProps
}: AppRouteViewProps) => {
  const isHomeRoute = route.kind === "root-redirect" || route.kind === "home";
  const homeRouteState = useHomeRouteState(isHomeRoute);
  const activeContext = activeContextForRoute(route);
  const routeTitleKey = routeTitleKeyForRoute(route);
  const fallbackContextLabel = contextLabelForRoute(route, shellProps.spaces);
  const contextDescription = contextDescriptionForRoute(route, shellProps.spaces);
  const [shellTitle, setShellTitle] = useState<{ key: string; label: string } | null>(null);
  const contextLabel = shellTitle?.key === routeTitleKey ? shellTitle.label : fallbackContextLabel;
  const handleShellTitleChange = useCallback(
    (title: string) => {
      const trimmedTitle = title.trim();
      const label = trimmedTitle.length > 0 ? trimmedTitle : fallbackContextLabel;
      setShellTitle((current) =>
        current?.key === routeTitleKey && current.label === label ? current : { key: routeTitleKey, label }
      );
    },
    [fallbackContextLabel, routeTitleKey]
  );
  const routeShellProps: RouterShellProps = {
    ...shellProps,
    onOpenSearch: isHomeRoute
      ? () => {
          homeRouteState.closeQuickThoughts({ restoreFocus: false });
          setSearchOpen(true);
        }
      : shellProps.onOpenSearch,
    onQuickThoughtsOpenChange: isHomeRoute
      ? (open, options) => {
          if (open) {
            homeRouteState.openQuickThoughts();
            return;
          }

          homeRouteState.closeQuickThoughts(options);
        }
      : shellProps.onQuickThoughtsOpenChange,
    quickThoughtsOpen: isHomeRoute ? homeRouteState.isQuickThoughtsOpen : shellProps.quickThoughtsOpen
  };
  let routeContent;

  useEffect(() => {
    setShellTitle((current) => (current?.key === routeTitleKey ? current : null));
  }, [routeTitleKey]);

  const joiningSpace = "spaceId" in route
    ? shellProps.spaces.find((space) => space.id === route.spaceId && space.membershipStatus === "joining")
    : undefined;
  if (joiningSpace) {
    routeContent = <SpaceJoiningShellState spaceName={joiningSpace.name} />;
  } else switch (route.kind) {
    case "root-redirect":
    case "home":
      routeContent = (
        <HomeRouteView
          navigate={navigate}
          onCreateSpace={shellProps.onCreateSpace}
          onLikelySpaceChange={onLikelySpaceChange}
          onSelectSpace={shellProps.onSelectSpace}
          routeState={homeRouteState}
        />
      );
      break;
    case "spaces":
      routeContent = (
        <SpacesRouteView
          navigate={navigate}
          onRequestDeleteSpace={onRequestDeleteSpace}
          onShellTitleChange={handleShellTitleChange}
        />
      );
      break;
    case "space-redirect":
    case "space-overview":
      routeContent = (
        <SpaceOverviewRouteView
          navigate={navigate}
          onRequestDeleteSpace={onRequestDeleteSpace}
          onShellTitleChange={handleShellTitleChange}
          spaceId={route.spaceId}
        />
      );
      break;
    case "space-projects":
      routeContent = (
        <SpaceProjectsRouteView
          navigate={navigate}
          onShellTitleChange={handleShellTitleChange}
          spaceId={route.spaceId}
        />
      );
      break;
    case "project":
      routeContent = (
        <ProjectRouteView
          navigate={navigate}
          onShellTitleChange={handleShellTitleChange}
          requestedProjectId={route.projectId}
          spaceId={route.spaceId}
        />
      );
      break;
    case "not-found":
      routeContent = <NotFoundShellState onReturnHome={() => navigate("/home")} />;
      break;
  }

  return (
    <AppShell {...routeShellProps} activeContext={activeContext} contextDescription={contextDescription} contextLabel={contextLabel}>
      <SpaceMembersSource.Provider value={useSpaceMembers}>{routeContent}</SpaceMembersSource.Provider>
    </AppShell>
  );
};

const routeTitleKeyForRoute = (route: MatchedAppRoute): string => `${route.kind}:${route.pathname}`;

const activeContextForRoute = (route: MatchedAppRoute): ShellContextKind => {
  if (route.kind === "root-redirect") {
    return "home";
  }

  return route.activeContext;
};

const contextDescriptionForRoute = (
  route: MatchedAppRoute,
  spaces: RouterShellProps["spaces"]
): string | undefined => {
  const spaceName = "spaceId" in route
    ? spaces.find((space) => space.id === route.spaceId)?.name
    : undefined;
  switch (route.kind) {
    case "project":
      return spaceName ? `Project in ${spaceName}` : "Project";
    case "space-redirect":
    case "space-overview":
      return "Space";
    default:
      return undefined;
  }
};

const contextLabelForRoute = (
  route: MatchedAppRoute,
  spaces: RouterShellProps["spaces"]
): string => {
  const spaceName = "spaceId" in route
    ? spaces.find((space) => space.id === route.spaceId)?.name
    : undefined;
  switch (route.kind) {
    case "root-redirect":
    case "home":
      return "Home";
    case "spaces":
      return "Spaces";
    case "space-redirect":
    case "space-overview":
      return spaceName ?? "Space";
    case "space-projects":
      return spaceName ? `Projects in ${spaceName}` : "Space Projects";
    case "project":
      return "Project";
    case "not-found":
      return "Facets";
  }
};
