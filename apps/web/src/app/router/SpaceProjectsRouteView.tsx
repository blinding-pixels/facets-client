import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useEffect } from "react";
import { UnavailableShellState } from "../shell/states/UnavailableShellState";
import { useShellRuntime } from "../providers/ShellProvider";
import { SpaceProjectsScreen, useSpaceProjectsRuntime } from "../../features/spaces";
import { useSpaceProjectsRouteState } from "./spaceProjectsRouteState";
import { useRouteReadyFocus } from "./routeReadyFocus";

interface SpaceProjectsRouteViewProps {
  navigate: (href: string) => void;
  onShellTitleChange: (title: string) => void;
  spaceId: string;
}

export const SpaceProjectsRouteView = ({
  navigate,
  onShellTitleChange,
  spaceId
}: SpaceProjectsRouteViewProps) => {
  const { spacesSnapshot } = useAppRuntime();
  const { refresh, reportStatus } = useShellRuntime();
  const routeState = useSpaceProjectsRouteState();
  const runtime = useSpaceProjectsRuntime({
    spacesSnapshot,
    navigate,
    refreshShell: refresh,
    reportStatus,
    spaceId
  });
  useRouteReadyFocus(runtime.status === "ready", `space-projects:${spaceId}`);

  const shellTitle = runtime.status === "ready"
    ? `Projects in ${runtime.runtime.spaceName}`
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

  return (
    <SpaceProjectsScreen
      createProjectRequested={routeState.createProjectRequested}
      onCreateProjectRequestConsumed={routeState.clearCreateProjectRequest}
      runtime={runtime.runtime}
    />
  );
};
