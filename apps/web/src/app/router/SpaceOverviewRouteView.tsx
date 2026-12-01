import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useEffect } from "react";
import { UnavailableShellState } from "../shell/states/UnavailableShellState";
import { useShellRuntime } from "../providers/ShellProvider";
import { usePlatform } from "../../platform/context";
import { SpaceOverviewScreen, useSpaceOverviewRuntime } from "../../features/spaces";
import { useSpaceOverviewRouteState } from "./spaceOverviewRouteState";
import { useRouteReadyFocus } from "./routeReadyFocus";
import type { SharedSurfaceSelectedItem } from "../../features/shared-surfaces";

interface SpaceOverviewRouteViewProps {
  navigate: (href: string) => void;
  onShellTitleChange: (title: string) => void;
  onRequestDeleteSpace: Parameters<typeof useSpaceOverviewRuntime>[0]["requestDeleteSpace"];
  spaceId: string;
}

export const SpaceOverviewRouteView = ({
  navigate,
  onShellTitleChange,
  onRequestDeleteSpace,
  spaceId
}: SpaceOverviewRouteViewProps) => {
  const { spacesSnapshot } = useAppRuntime();
  const { previewCapture } = useShellRuntime();
  const { spacesAdapter } = usePlatform();
  const routeState = useSpaceOverviewRouteState();
  const runtime = useSpaceOverviewRuntime({
    spacesSnapshot,
    activeOverviewSurface: routeState.activeSurface,
    activeFileId: routeState.activeFileId,
    navigate,
    requestDeleteSpace: onRequestDeleteSpace,
    previewCapture,
    selectedItem: selectedSharedItemForSpaceRoute(routeState.activeSurface, routeState.activeItemId),
    setActiveFileId: routeState.setActiveFileId,
    setActiveOverviewSurface: routeState.setActiveSurface,
    spaceId
  });
  useRouteReadyFocus(runtime.status === "ready", `space-overview:${spaceId}`);

  useEffect(() => {
    void spacesAdapter.openSpace({ spaceId });
  }, [spacesAdapter, spaceId]);

  const shellTitle =
    runtime.status === "ready"
      ? runtime.runtime.unavailableState?.heading ?? runtime.runtime.spaceName
      : runtime.contextLabel;

  useEffect(() => {
    onShellTitleChange(shellTitle);
  }, [onShellTitleChange, shellTitle]);

  if (runtime.status === "loading") {
    return null;
  }

  if (runtime.status === "unavailable") {
    return <UnavailableShellState description={runtime.description} onRetry={runtime.retry} />;
  }

  return <SpaceOverviewScreen runtime={runtime.runtime} />;
};

const selectedSharedItemForSpaceRoute = (
  activeSurface: ReturnType<typeof useSpaceOverviewRouteState>["activeSurface"],
  activeItemId: string | null
): SharedSurfaceSelectedItem | null => {
  if (!activeItemId) {
    return null;
  }

  switch (activeSurface) {
    case "calendar":
      return { id: activeItemId, kind: "event" };
    case "tasks":
      return { id: activeItemId, kind: "task" };
    case "reminders":
      return { id: activeItemId, kind: "reminder" };
    default:
      return null;
  }
};
