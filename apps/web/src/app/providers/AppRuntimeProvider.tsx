import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type {
  AppRuntimeDegradedSurfaceDto,
  AppRuntimeSnapshotDto,
  AppRuntimeSurfaceDto,
  AppRuntimeSurfaceSnapshotDto,
  QueryHomeReadModelResponseDto,
} from "@facets/contracts";
import { usePlatform } from "../../platform/context";
import {
  reconcileAppRuntimeSnapshot,
  reconcileHomeReadModelSnapshot,
} from "./appRuntimeReconciliation";
import {
  allHostReadModelQueryKeys,
  hostReadModelQueryKeysForSurfaces,
  invalidateHostReadModelQueries,
  supersedeHostReadModelQueries,
} from "../host-changes/queryInvalidation";
import { discardUnconfirmedYdocSavesForRetractedSpaces } from "../../platform/runtime/yjs/opaqueYdocPersistence";
import { appRuntimeQueryKeys } from "./appRuntimeQueryKeys";
import { setQueryDataForAuthorityGeneration } from "./query";
import { runtimeQueryKeys, type RuntimeStatus } from "../../platform/runtime";

interface AppRuntimeContextValue {
  snapshotError: unknown;
  degradedSurfaces: AppRuntimeDegradedSurfaceDto[];
  generation: number;
  homeSnapshot: AppRuntimeSnapshotDto["home"];
  isLoading: boolean;
  profileSnapshot: AppRuntimeSnapshotDto["profile"];
  refresh: () => Promise<void>;
  retractedAtBySpaceId: Readonly<Record<string, number>>;
  spacesSnapshot: AppRuntimeSnapshotDto["spaces"];
  applyHomeSnapshot: (snapshot: QueryHomeReadModelResponseDto) => void;
}

const AppRuntimeContext = createContext<AppRuntimeContextValue | null>(null);

const UPDATE_SUBSCRIPTION_RETRY_BASE_MS = 1_000;
const UPDATE_SUBSCRIPTION_RETRY_MAX_MS = 30_000;

const runtimeProviderUnavailableSurface: AppRuntimeDegradedSurfaceDto = {
  surface: "runtime",
  unavailableReason: "provider-unavailable",
  retryable: true,
};

export const AppRuntimeProvider = ({ children }: { children: ReactNode }) => {
  const { appRuntimeAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const [authorityGeneration] = useState(
    () =>
      queryClient.getQueryData<RuntimeStatus>(runtimeQueryKeys.backend)?.authorityGeneration ??
      null,
  );
  const [updateSubscriptionFailed, setUpdateSubscriptionFailed] =
    useState(false);
  const [updateSubscriptionAttempt, setUpdateSubscriptionAttempt] = useState(0);
  const [liveHostGeneration, setLiveHostGeneration] = useState<number | null>(null);
  const [recoveringUpdates, setRecoveringUpdates] = useState(false);
  const [retractedAtBySpaceId, setRetractedAtBySpaceId] = useState<
    Readonly<Record<string, number>>
  >({});
  const runtimeQuery = useQuery<AppRuntimeSnapshotDto>({
    queryKey: appRuntimeQueryKeys.all,
    gcTime: 0,
    staleTime: 0,
    queryFn: async () => {
      const nextSnapshot = await appRuntimeAdapter.querySnapshot();
      const currentSnapshot = queryClient.getQueryData<AppRuntimeSnapshotDto>(
        appRuntimeQueryKeys.all,
      );
      if (!currentSnapshot) {
        return nextSnapshot;
      }
      if (nextSnapshot.generation <= currentSnapshot.generation) {
        return currentSnapshot;
      }
      return reconcileAppRuntimeSnapshot(currentSnapshot, nextSnapshot);
    },
  });
  const snapshot = runtimeQuery.data ?? null;

  const refresh = useCallback(async () => {
    await queryClient.cancelQueries({
      queryKey: appRuntimeQueryKeys.all,
      exact: true,
    });
    await queryClient.refetchQueries({
      queryKey: appRuntimeQueryKeys.all,
      exact: true,
    }, { throwOnError: true });
  }, [queryClient]);

  const invalidateHostReadModels = useCallback(
    (queryKeys: readonly (readonly unknown[])[]) => {
      void invalidateHostReadModelQueries(queryClient, queryKeys);
    },
    [queryClient],
  );

  const applySurfaces = useCallback(
    (generation: number, invalidated: AppRuntimeSurfaceDto[], surfaces: AppRuntimeSurfaceSnapshotDto) => {
      setQueryDataForAuthorityGeneration<AppRuntimeSnapshotDto>(
        queryClient,
        authorityGeneration,
        appRuntimeQueryKeys.all,
        (current) => {
          if (!current || generation <= current.generation) {
            return current;
          }

          return reconcileAppRuntimeSnapshot(current, {
            ...current,
            generation,
            home: invalidated.includes("home") ? surfaces.home : current.home,
            profile: invalidated.includes("profile") ? surfaces.profile : current.profile,
            spaces: invalidated.includes("spaces") ? surfaces.spaces : current.spaces,
            degradedSurfaces: current.degradedSurfaces.filter(
              ({ surface }) => !invalidated.includes(surface),
            ),
          });
        },
      );
    },
    [authorityGeneration, queryClient],
  );

  const applyHomeSnapshot = useCallback(
    (homeSnapshot: QueryHomeReadModelResponseDto) => {
      setQueryDataForAuthorityGeneration<AppRuntimeSnapshotDto>(
        queryClient,
        authorityGeneration,
        appRuntimeQueryKeys.all,
        (current) => {
          if (!current) {
            return current;
          }

          const home = reconcileHomeReadModelSnapshot(current.home, homeSnapshot);
          return home === current.home ? current : { ...current, home };
        },
      );
    },
    [authorityGeneration, queryClient],
  );

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => {};
    let retryTimer: number | undefined;

    void appRuntimeAdapter
      .subscribeUpdated((event) => {
        if (disposed) {
          return;
        }

        if (event.retractedSpaceIds.length > 0) {
          discardUnconfirmedYdocSavesForRetractedSpaces(event.retractedSpaceIds);
          const retractedAt = Date.now();
          setRetractedAtBySpaceId((current) => ({
            ...current,
            ...Object.fromEntries(
              event.retractedSpaceIds.map((spaceId) => [spaceId, retractedAt]),
            ),
          }));
        }
        const invalidatedQueryKeys = hostReadModelQueryKeysForSurfaces(event.invalidated);
        if (event.retractedSpaceIds.length > 0) {
          void supersedeHostReadModelQueries(queryClient, invalidatedQueryKeys);
        } else {
          invalidateHostReadModels(invalidatedQueryKeys);
        }

        const current = queryClient.getQueryData<AppRuntimeSnapshotDto>(
          appRuntimeQueryKeys.all,
        );
        if (current && event.generation <= current.generation) {
          return;
        }

        const surfaces = event.surfaces ?? null;
        if (
          surfaces &&
          current &&
          event.generation === current.generation + 1 &&
          hasCompleteSurfaceCoverage(event.invalidated)
        ) {
          applySurfaces(event.generation, event.invalidated, surfaces);
          return;
        }

        void refresh().catch(() => {});
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }

        unsubscribe = nextUnsubscribe;
        if (updateSubscriptionAttempt > 0) {
          setRecoveringUpdates(true);
          invalidateHostReadModels(allHostReadModelQueryKeys);
        }
        setUpdateSubscriptionFailed(false);
        return appRuntimeAdapter.queryGeneration().then(
          (generation) => {
            if (!disposed) {
              setLiveHostGeneration(generation);
            }
          },
          () => {
            if (!disposed) {
              setRecoveringUpdates(false);
              void refresh().catch(() => {});
            }
          },
        );
      })
      .catch(() => {
        if (!disposed) {
          setUpdateSubscriptionFailed(true);
          retryTimer = window.setTimeout(
            () => setUpdateSubscriptionAttempt((attempt) => attempt + 1),
            Math.min(UPDATE_SUBSCRIPTION_RETRY_MAX_MS, UPDATE_SUBSCRIPTION_RETRY_BASE_MS * 2 ** updateSubscriptionAttempt),
          );
        }
      });

    return () => {
      disposed = true;
      window.clearTimeout(retryTimer);
      unsubscribe();
    };
  }, [
    appRuntimeAdapter,
    applySurfaces,
    invalidateHostReadModels,
    queryClient,
    refresh,
    updateSubscriptionAttempt,
  ]);

  useEffect(() => {
    if (liveHostGeneration === null || !snapshot) {
      return;
    }
    if (snapshot.generation >= liveHostGeneration) {
      setLiveHostGeneration(null);
      setRecoveringUpdates(false);
      return;
    }
    invalidateHostReadModels(allHostReadModelQueryKeys);
    void refresh().catch(() => {});
  }, [invalidateHostReadModels, liveHostGeneration, refresh, snapshot]);

  const value = useMemo<AppRuntimeContextValue>(
    () => ({
      applyHomeSnapshot,
      snapshotError: runtimeQuery.error,
      degradedSurfaces: degradedSurfacesForSnapshot(
        snapshot,
        runtimeQuery.isError || updateSubscriptionFailed || recoveringUpdates,
      ),
      generation: snapshot?.generation ?? 0,
      homeSnapshot: snapshot?.home ?? null,
      isLoading: runtimeQuery.isPending && !snapshot,
      profileSnapshot: snapshot?.profile ?? null,
      refresh,
      retractedAtBySpaceId,
      spacesSnapshot: snapshot?.spaces ?? null,
    }),
    [
      applyHomeSnapshot,
      recoveringUpdates,
      refresh,
      retractedAtBySpaceId,
      runtimeQuery.isError,
      runtimeQuery.error,
      snapshot,
      updateSubscriptionFailed,
    ],
  );

  return (
    <AppRuntimeContext.Provider value={value}>
      {children}
    </AppRuntimeContext.Provider>
  );
};

const degradedSurfacesForSnapshot = (
  snapshot: AppRuntimeSnapshotDto | null,
  queryFailed: boolean,
): AppRuntimeDegradedSurfaceDto[] => {
  const surfaces = snapshot?.degradedSurfaces ?? [];
  if (!queryFailed) {
    return surfaces;
  }
  if (
    surfaces.some(
      (surface) =>
        surface.surface === runtimeProviderUnavailableSurface.surface &&
        surface.unavailableReason ===
          runtimeProviderUnavailableSurface.unavailableReason,
    )
  ) {
    return surfaces;
  }
  return [...surfaces, runtimeProviderUnavailableSurface];
};

export const useAppRuntime = (): AppRuntimeContextValue => {
  const context = useContext(AppRuntimeContext);

  if (!context) {
    throw new Error("AppRuntimeProvider is required.");
  }

  return context;
};

const hasCompleteSurfaceCoverage = (
  invalidated: AppRuntimeSurfaceDto[],
): boolean =>
  invalidated.every((surface) => {
    switch (surface) {
      case "documents":
      case "home":
      case "profile":
      case "spaces":
      case "files":
      case "account-settings":
        return true;
      case "runtime":
      case "workspace":
        return false;
    }
  });
