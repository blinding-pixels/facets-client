import { useMemo } from "react";
import type {
  AccountBootstrapStatusDto,
  CaptureSurfaceScopeDto,
  ShellProfile,
  SpacesReadModelProjectDto,
} from "@facets/contracts";
import type { AppShellProps } from "../shell/types";
import { useShellRuntime } from "../providers/ShellProvider";
import { captureScopeKey } from "../shell/CaptureBar";
import { RouterSearchOverlay } from "./RouterSearchOverlay";
import type { MatchedAppRoute } from "./routes";
import { buildProjectCreationHref, type DeleteSpaceRequestTarget } from "../../features/spaces";

export type RouterShellProps = Omit<AppShellProps, "activeContext" | "children" | "contextLabel">;

interface UseRouterShellPropsOptions {
  accountStatus: AccountBootstrapStatusDto | null;
  likelySpaceId?: string | null;
  navigate: (href: string, options?: { replace?: boolean }) => void;
  notificationsBlocked?: boolean;
  onRequestDeleteSpace: (space: DeleteSpaceRequestTarget, invoker?: HTMLElement | null) => void;
  onStartOver?: AppShellProps["onStartOver"];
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
  likelySpaceId = null,
  navigate,
  notificationsBlocked = false,
  onRequestDeleteSpace,
  onStartOver,
  openSearch,
  route,
  searchOpen,
  setSearchOpen
}: UseRouterShellPropsOptions): RouterShellProps => {
  const shell = useShellRuntime();

  return useMemo(
    () => {
      const { current: captureScope, options: captureScopeOptions } = captureDestinationsForRoute(
        route,
        shell.spaces,
        shell.spacesSnapshot?.projects ?? [],
        likelySpaceId
      );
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
        onStartOver,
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
    [accountStatus, likelySpaceId, navigate, notificationsBlocked, onRequestDeleteSpace, onStartOver, openSearch, route, searchOpen, setSearchOpen, shell]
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

export const NO_CAPTURE_DESTINATION: CaptureSurfaceScopeDto = { kind: "home", label: "" };

const spaceScope = (space: { id: string; name: string }): CaptureSurfaceScopeDto => ({
  kind: "space",
  label: space.name,
  spaceId: space.id
});

export const captureDestinationsForRoute = (
  route: MatchedAppRoute,
  spaces: ReadonlyArray<{ id: string; name: string; canPublish?: boolean }>,
  projects: ReadonlyArray<SpacesReadModelProjectDto>,
  likelySpaceId: string | null
): { current: CaptureSurfaceScopeDto; options: CaptureSurfaceScopeDto[] } => {
  const openSpace = "spaceId" in route ? spaces.find((space) => space.id === route.spaceId) : undefined;
  const options: CaptureSurfaceScopeDto[] = !openSpace
    ? spaces.filter((space) => space.canPublish === true).map(spaceScope)
    : openSpace.canPublish === true
      ? [
          spaceScope(openSpace),
          ...projects
            .filter((project) => project.spaceId === openSpace.id && project.isAccessible)
            .sort((left, right) => left.visibleOrder - right.visibleOrder)
            .map((project) => ({
              kind: "project" as const,
              label: project.name,
              spaceId: openSpace.id,
              projectId: project.sourceProjectId
            }))
        ]
      : [];
  const wanted =
    route.kind === "project" ? `project:${route.spaceId}:${route.projectId}` : `space:${openSpace?.id ?? likelySpaceId}`;
  const current =
    options.find((option) => captureScopeKey(option) === wanted) ??
    options[0] ??
    (openSpace ? spaceScope(openSpace) : NO_CAPTURE_DESTINATION);
  return { current, options };
};
