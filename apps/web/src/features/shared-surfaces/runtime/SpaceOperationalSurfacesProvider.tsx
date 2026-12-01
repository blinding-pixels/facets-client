import type { QuerySpacesReadModelResponseDto, SpaceRefusalReasonDto } from "@facets/contracts";
import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useSyncExternalStore,
  type ReactNode
} from "react";
import {
  useSpaceOperationalSurfaces,
  type SpaceOperationalRecords,
  type SpaceOperationalSurfacesRuntime
} from "./useSpaceOperationalSurfaces";

const SpaceOperationalSurfacesContext = createContext<SpaceOperationalSurfacesRuntime | null>(null);

interface SpaceOperationalSurfacesProviderProps {
  children: ReactNode;
  retractedAtBySpaceId: Readonly<Record<string, number>>;
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
}

export const SpaceOperationalSurfacesProvider = ({
  children,
  retractedAtBySpaceId,
  spacesSnapshot
}: SpaceOperationalSurfacesProviderProps) => {
  const spaceIds = useMemo(
    () => (spacesSnapshot?.spaces ?? []).map((space) => space.spaceId),
    [spacesSnapshot?.spaces]
  );
  const runtime = useSpaceOperationalSurfaces({
    queryScope: spacesSnapshot ? { context: "home" } : null,
    spaceIds,
    retractedAtBySpaceId
  });

  return (
    <SpaceOperationalSurfacesContext.Provider value={runtime}>
      {children}
    </SpaceOperationalSurfacesContext.Provider>
  );
};

export const useSpaceOperationalSurfacesRuntime = (): SpaceOperationalSurfacesRuntime => {
  const runtime = useContext(SpaceOperationalSurfacesContext);

  if (!runtime) {
    throw new Error("SpaceOperationalSurfacesProvider is required.");
  }

  return runtime;
};

export const useAllSpaceOperationalRecords = (): {
  spaces: readonly SpaceOperationalRecords[];
  revision: number;
} => {
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const revision = useSyncExternalStore(
    surfaces.subscribeAll,
    surfaces.allRevision,
    surfaces.allRevision
  );
  const { allSpaces } = surfaces;
  const spaces = useMemo(() => allSpaces(), [allSpaces, revision]);
  return { spaces, revision };
};

export type SpaceOperationalSurfaceReadState = "loading" | "failed" | "unavailable" | "ready";

export const useSpaceOperationalRecords = (spaceId: string): {
  space: SpaceOperationalRecords | null;
  revision: number;
  readState: SpaceOperationalSurfaceReadState;
  unavailableReason: SpaceRefusalReasonDto | null;
} => {
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const subscribe = useCallback(
    (observer: () => void) => surfaces.subscribeSpace(spaceId, observer),
    [spaceId, surfaces]
  );
  const snapshot = useCallback(() => surfaces.spaceRevision(spaceId), [spaceId, surfaces]);
  const revision = useSyncExternalStore(subscribe, snapshot, snapshot);
  const space = surfaces.recordsForSpace(spaceId);
  const unavailableReason = surfaces.unavailableReasonForSpace(spaceId);
  return {
    space,
    revision,
    readState: spaceOperationalSurfaceReadState(surfaces, space, unavailableReason),
    unavailableReason
  };
};

export const spaceOperationalSurfaceReadState = (
  surfaces: Pick<SpaceOperationalSurfacesRuntime, "isLoading" | "loadFailed">,
  space: SpaceOperationalRecords | null,
  unavailableReason: SpaceRefusalReasonDto | null
): SpaceOperationalSurfaceReadState => {
  if (space) {
    return "ready";
  }
  if (unavailableReason) {
    return "unavailable";
  }
  if (surfaces.isLoading) {
    return "loading";
  }
  return surfaces.loadFailed ? "failed" : "unavailable";
};
