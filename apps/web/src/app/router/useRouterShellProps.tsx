import { useMemo } from "react";
import type {
  AccountBootstrapStatusDto,
  CaptureSurfaceScopeDto,
  ShellProfile,
  SpacesReadModelProjectDto,
} from "@facets/contracts";
import type { AppShellProps } from "../shell/types";
import { useShellRuntime } from "../providers/ShellProvider";
import { RouterSearchOverlay } from "./RouterSearchOverlay";
import type { MatchedAppRoute } from "./routes";
import { buildProjectCreationHref, type DeleteSpaceRequestTarget } from "../../features/spaces";

export type RouterShellProps = Omit<AppShellProps, "activeContext" | "children" | "contextLabel">;

interface UseRouterShellPropsOptions {
  accountStatus: AccountBootstrapStatusDto | null;
  navigate: (href: string, options?: { replace?: boolean }) => void;
  notificationsBlocked?: boolean;
  onRequestDeleteSpace: (space: DeleteSpaceRequestTarget, invoker?: HTMLElement | null) => void;
  openSearch: () => void;
  route: MatchedAppRoute;
  runtimeStatus:
    | {
        locked: boolean;
      }
    | null;
  searchOpen: boolean;
  setSearchOpen: (open: boolean) => void;
}

export const useRouterShellProps = ({
  accountStatus,
  navigate,
  notificationsBlocked = false,
  onRequestDeleteSpace,
  openSearch,
  route,
  searchOpen,
  setSearchOpen
}: UseRouterShellPropsOptions): RouterShellProps => {
  const shell = useShellRuntime();

  return useMemo(
    () => {
      const routeScope = captureScopeForRoute(route, shell.spaces);
      const captureScopeOptions = captureScopeOptionsForRoute(
        route,
        shell.spaces,
        shell.spacesSnapshot?.projects ?? [],
        routeScope
      );
      const captureScope =
        captureScopeOptions.find((option) => captureScopeKey(option) === captureScopeKey(routeScope)) ??
        captureScopeOptions[0];
      const accountProfile = shellProfileForAccountStatus(accountStatus);
      const activeSpaceId = activeSpaceIdForRoute(route);

      return {
        activeSpaceId,
        captureResultLabel: shell.captureResultLabel,
        captureScope,
        captureScopeOptions,
        notifications: shell.notifications,
        notificationsBlocked,
        onCapturePreview: shell.previewCapture,
        onCaptureSubmit: shell.submitCapture,
        onCreateProject: activeSpaceId && shell.spaces.find((space) => space.id === activeSpaceId)?.canPublish
          ? () => navigate(buildProjectCreationHref(activeSpaceId))
          : undefined,
        onCreateSpace: () => navigate("/spaces?create=space"),
        onDeleteSpace: onRequestDeleteSpace,
        onDismissQuickThought: (thoughtId: string) => {
          void shell.dismissQuickThought(thoughtId);
        },
        onMarkNotificationRead: shell.markNotificationRead,
        onNavigateNotification: (routePath: string) => navigate(routePath),
        onRetryMembershipAction: (actionId: string, spaceId: string) => {
          void shell.retryMembershipAction(actionId, spaceId);
        },
        onOpenSearch: openSearch,
        onSubmitQuickThought: async (text: string) => {
          const draft = { kind: "thought" as const, text };
          return shell.submitCapture(text, draft, captureScope);
        },
        onSelectContext: (context) => navigate(context === "home" ? "/home" : "/spaces"),
        onSelectSpace: (spaceId: string) => navigate(`/spaces/${encodeURIComponent(spaceId)}/overview`),
        profile: accountProfile ?? shell.profile,
        profileMenuLabel: shell.profileMenuLabel,
        retirementReason: accountStatus?.retirementReason ?? null,
        quickThoughts: shell.quickThoughts,
        searchOverlay: (
          <RouterSearchOverlay
            navigate={navigate}
            route={route}
            searchOpen={searchOpen}
            setSearchOpen={setSearchOpen}
          />
        ),
        searchOverlayOpen: searchOpen,
        spaces: shell.spaces,
        spacesSnapshot: shell.spacesSnapshot
      };
    },
    [accountStatus, navigate, notificationsBlocked, onRequestDeleteSpace, openSearch, route, searchOpen, setSearchOpen, shell]
  );
};

const activeSpaceIdForRoute = (route: MatchedAppRoute): string | null => {
  switch (route.kind) {
    case "space-redirect":
    case "space-overview":
    case "space-projects":
    case "project":
      return route.spaceId;
    default:
      return null;
  }
};

export const shellProfileForAccountStatus = (
  status: AccountBootstrapStatusDto | null | undefined
): ShellProfile | null => {
  const firstName = trimmedProfilePart(status?.profile?.firstName);
  const lastName = trimmedProfilePart(status?.profile?.lastName);
  const name = [firstName, lastName].filter(Boolean).join(" ");
  if (!name) {
    return null;
  }

  return {
    initials: profileInitials(firstName, lastName),
    name
  };
};

const trimmedProfilePart = (value: string | null | undefined): string | null => {
  const trimmed = value?.trim();
  return trimmed ? trimmed : null;
};

const profileInitials = (
  firstName: string | null,
  lastName: string | null
): string => {
  const initials = [firstName, lastName]
    .filter(Boolean)
    .map((part) => Array.from(part as string)[0])
    .filter(Boolean)
    .join("")
    .toLocaleUpperCase();

  return initials;
};

export const captureScopeForRoute = (
  route: MatchedAppRoute,
  spaces: ReadonlyArray<{ id: string; name: string }> = []
): CaptureSurfaceScopeDto => {
  switch (route.kind) {
    case "home":
    case "root-redirect":
    case "not-found":
      return { kind: "home", label: "Home" };
    case "spaces":
      return { kind: "home", label: "Spaces" };
    case "space-redirect":
    case "space-overview":
    case "space-projects":
      return {
        kind: "space",
        label: spaces.find((space) => space.id === route.spaceId)?.name ?? "Shared Space",
        spaceId: route.spaceId
      };
    case "project":
      return {
        kind: "project",
        label: "Project",
        spaceId: route.spaceId,
        projectId: route.projectId
      };
  }
};

export const captureScopeOptionsForRoute = (
  route: MatchedAppRoute,
  spaces: ReadonlyArray<{ id: string; name: string; canPublish?: boolean }>,
  projects: ReadonlyArray<SpacesReadModelProjectDto>,
  routeScope: CaptureSurfaceScopeDto
): CaptureSurfaceScopeDto[] => {
  const publishable = spaces.filter((space) => space.canPublish === true);
  const options: CaptureSurfaceScopeDto[] = [
    routeScope.kind === "home" ? routeScope : { kind: "home", label: "Home" },
    ...publishable.map((space) => ({
      kind: "space" as const,
      label: space.name,
      spaceId: space.id
    }))
  ];
  if (route.kind === "project" && publishable.some((space) => space.id === route.spaceId)) {
    const project = projects.find(
      (entry) => entry.spaceId === route.spaceId && entry.sourceProjectId === route.projectId && entry.isAccessible
    );
    if (project) {
      options.push({ kind: "project", label: project.name, spaceId: route.spaceId, projectId: route.projectId });
    }
  }
  return options;
};

const captureScopeKey = (scope: CaptureSurfaceScopeDto): string => {
  switch (scope.kind) {
    case "home":
      return `home:${scope.label}`;
    case "space":
      return `space:${scope.spaceId}`;
    case "project":
      return `project:${scope.spaceId}:${scope.projectId}`;
  }
};
