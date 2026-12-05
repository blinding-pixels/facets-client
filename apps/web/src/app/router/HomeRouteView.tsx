import { useEffect } from "react";
import { UnavailableShellState } from "../shell/states/UnavailableShellState";
import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useShellRuntime } from "../providers/ShellProvider";
import { HomeScreen } from "../../features/home";
import { useHomeRouteRuntime } from "../../features/home/hooks/useHomeRouteRuntime";
import type { HomeRouteState } from "./homeRouteState";
import { useRouteReadyFocus } from "./routeReadyFocus";
import type { SharedSurfaceSelectedItem } from "../../features/shared-surfaces";

interface HomeRouteViewProps {
  onCreateSpace: () => void;
  onLikelySpaceChange: (spaceId: string | null) => void;
  onSelectSpace: (spaceId: string) => void;
  routeState: HomeRouteState;
}

export const HomeRouteView = ({ onCreateSpace, onLikelySpaceChange, onSelectSpace, routeState }: HomeRouteViewProps) => {
  const appRuntime = useAppRuntime();
  const { previewCapture, warmCaptureParser } = useShellRuntime();
  const runtime = useHomeRouteRuntime({
    appRuntime,
    calendarShown: routeState.activeSection === "calendar",
    previewCapture,
    selectedItem: selectedSharedItemForHomeRoute(routeState)
  });

  const homeReady = runtime.homeRouteData.status === "ready";
  useRouteReadyFocus(homeReady, "home");
  useEffect(() => {
    if (homeReady) warmCaptureParser();
  }, [homeReady, warmCaptureParser]);
  useEffect(() => onLikelySpaceChange(runtime.captureSpaceId), [onLikelySpaceChange, runtime.captureSpaceId]);

  if (runtime.homeRouteData.status === "loading") {
    return null;
  }

  if (runtime.homeRouteData.status === "unavailable") {
    return (
      <UnavailableShellState description={runtime.homeRouteData.description} onRetry={runtime.reloadHomeRuntime} />
    );
  }

  const homeRuntime = runtime.homeRouteData.runtime;

  return (
    <HomeScreen
      activeSection={routeState.activeSection}
      onSectionChange={routeState.setActiveSection}
      onCreateSpace={onCreateSpace}
      onOpenQuickThoughts={routeState.openQuickThoughts}
      onSelectSpace={onSelectSpace}
      runtime={homeRuntime}
      sharedSurfaceRuntime={runtime.sharedSurfaceRuntime}
      operationalSurfaceStatus={runtime.operationalSurfaceStatus}
      operationalSurfacesReady={runtime.operationalSurfacesReady}
      spaces={runtime.homeSpaces}
      streamRuntime={runtime.streamRuntime}
      streamSpaceOptions={runtime.streamSpaceOptions}
    />
  );
};

const selectedSharedItemForHomeRoute = (
  routeState: HomeRouteState
): SharedSurfaceSelectedItem | null => {
  if (!routeState.activeItemId) {
    return null;
  }

  switch (routeState.activeSection) {
    case "calendar":
      return { id: routeState.activeItemId, kind: "event" };
    case "tasks":
      return { id: routeState.activeItemId, kind: "task" };
    case "reminders":
      return { id: routeState.activeItemId, kind: "reminder" };
    default:
      return null;
  }
};
