import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useEffect, useState } from "react";
import { useShellRuntime } from "../providers/ShellProvider";
import { SpacesScreen, useSpacesRouteRuntime } from "../../features/spaces";
import { useAppRouter } from "./AppRouterContext";
import { useRouteReadyFocus } from "./routeReadyFocus";

interface SpacesRouteViewProps {
  navigate: (href: string) => void;
  onShellTitleChange: (title: string) => void;
  onRequestDeleteSpace: Parameters<typeof useSpacesRouteRuntime>[0]["requestDeleteSpace"];
}

export const SpacesRouteView = ({
  navigate,
  onRequestDeleteSpace,
  onShellTitleChange
}: SpacesRouteViewProps) => {
  const appRuntime = useAppRuntime();
  const { refresh, reportStatus } = useShellRuntime();
  const { location, replaceSearch } = useAppRouter();
  const [createSpaceRequestId, setCreateSpaceRequestId] = useState(0);
  const runtime = useSpacesRouteRuntime({
    spacesSnapshot: appRuntime.spacesSnapshot,
    spacesLoading: appRuntime.isLoading,
    spacesError: appRuntime.snapshotError,
    spacesUnavailableReason: appRuntime.degradedSurfaces.find(({ surface }) => surface === "spaces")?.unavailableReason ?? null,
    navigate,
    requestDeleteSpace: onRequestDeleteSpace,
    refreshShell: refresh,
    reportStatus
  });
  useRouteReadyFocus(runtime.status === "ready", "spaces");

  useEffect(() => {
    const searchParams = new URLSearchParams(location.search);
    if (searchParams.get("create") !== "space") {
      return;
    }

    setCreateSpaceRequestId((current) => current + 1);
    searchParams.delete("create");
    replaceSearch(searchParams, { replace: true });
  }, [location.search, replaceSearch]);

  useEffect(() => {
    onShellTitleChange("Spaces");
  }, [onShellTitleChange]);

  if (runtime.status === "loading") {
    return null;
  }

  return <SpacesScreen createSpaceRequestId={createSpaceRequestId} runtime={runtime.runtime} />;
};
