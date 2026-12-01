import type { ReactNode } from "react";
import { SpaceOperationalSurfacesProvider } from "../../features/shared-surfaces";
import { useAppRuntime } from "./AppRuntimeProvider";

export const AppSpaceOperationalSurfaces = ({ children }: { children: ReactNode }) => {
  const appRuntime = useAppRuntime();

  return (
    <SpaceOperationalSurfacesProvider
      retractedAtBySpaceId={appRuntime.retractedAtBySpaceId}
      spacesSnapshot={appRuntime.spacesSnapshot}
    >
      {children}
    </SpaceOperationalSurfacesProvider>
  );
};
