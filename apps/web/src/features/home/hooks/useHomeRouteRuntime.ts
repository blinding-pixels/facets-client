import { useLocalReminderStates } from "../../../platform/runtime";
import { useCallback, useMemo, useState } from "react";
import type {
  AppRuntimeDegradedSurfaceDto,
  QueryHomeReadModelResponseDto,
  QuerySpacesReadModelResponseDto
} from "@facets/contracts";
import { homeDailyBriefChangeInstants } from "../../../domains/home-dashboard";
import { useWallClock, type WallClockChangeInstants } from "../../../platform/runtime";
import { shellSpaceFromReadModel } from "../../../platform/read-models";
import { createHomeRuntime, type HomeOperationalSurfaceStatus, type HomeRuntime } from "../runtime";
import { dailyBriefGreetingChangeInstants } from "../runtime/dailyBriefViewModel";
import type { HomeSpaceOverviewItem } from "../types";
import { useStream } from "../../stream";
import { publicFailureMessageFromUnknown } from "../../../platform/ipc/publicFailure";
import {
  createSharedSurfaceContext,
  projectSharedOperationalSurfaceHome,
  spaceOperationalSurfaceReadState,
  useAllSpaceOperationalRecords,
  useSharedSurfaceRuntime,
  useOperationalTodayDay,
  useOperationalTodayItems,
  useSpaceOperationalSurfacesRuntime,
  type SharedOperationalSurfaceProjectionLabels,
  type SharedSurfaceCapturePreview,
  type SharedSurfaceContext,
  type SharedSurfaceSelectedItem,
  type SharedSurfaceTargetOption,
  type SharedSurfaceUnreadNotice,
  type SpaceOperationalSurfaceReadState
} from "../../shared-surfaces";

const HOME_RELOAD_FAILED_DESCRIPTION =
  "Home could not be reloaded from the host. You can retry.";
const HOME_SURFACES_READING_COPY = "Reading your Spaces' tasks, events, and reminders.";
const HOME_SURFACES_FAILED_COPY = "Facets couldn't read your Spaces' tasks, events, and reminders.";

type HomeRouteDataState =
  | { status: "loading" }
  | {
      status: "ready";
      runtime: HomeRuntime;
      spacesSnapshot: QuerySpacesReadModelResponseDto;
      sourceHomeSnapshot: QueryHomeReadModelResponseDto;
    }
  | { status: "unavailable"; description: string };

interface UseHomeRouteRuntimeOptions {
  appRuntime: HomeRouteAppRuntime;
  calendarShown?: boolean;
  previewCapture?: SharedSurfaceCapturePreview;
  selectedItem?: SharedSurfaceSelectedItem | null;
}

interface HomeRouteAppRuntime {
  degradedSurfaces: AppRuntimeDegradedSurfaceDto[];
  homeSnapshot: QueryHomeReadModelResponseDto | null;
  isLoading: boolean;
  refresh: () => Promise<void>;
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
}

export const useHomeRouteRuntime = ({
  appRuntime,
  calendarShown = false,
  previewCapture,
  selectedItem = null
}: UseHomeRouteRuntimeOptions) => {
  const [reloadFailureDescription, setReloadFailureDescription] = useState<string | null>(null);
  const resolvedHomeSnapshot = appRuntime.homeSnapshot;
  const spacesSourceSnapshot = appRuntime.spacesSnapshot;
  const operationalSurfaces = useSpaceOperationalSurfacesRuntime();
  const operationalSurfaceSnapshot = useAllSpaceOperationalRecords();
  const labelsBySpaceId = useMemo(
    () => buildHomeSurfaceLabels(spacesSourceSnapshot),
    [spacesSourceSnapshot?.projects, spacesSourceSnapshot?.spaces]
  );
  const localReminderStates = useLocalReminderStates();
  const today = useWallClock();
  const projectedSurfaces = useMemo(
    () =>
      projectSharedOperationalSurfaceHome(operationalSurfaceSnapshot.spaces, {
        localReminderStates, referenceDate: today,
        labelsBySpaceId
      }),
    [
      labelsBySpaceId,
      localReminderStates,
      today,
      operationalSurfaceSnapshot.spaces
    ]
  );
  const todayDayRead = useOperationalTodayDay();
  const todayDay = todayDayRead.data?.today ?? null;
  const homeChangeInstants = useCallback<WallClockChangeInstants>(
    (now) => [...homeDailyBriefChangeInstants(todayDay), ...dailyBriefGreetingChangeInstants(now)],
    [todayDay]
  );
  const now = useWallClock(homeChangeInstants);
  const resolvedHomeRuntime = useMemo(
    () => resolvedHomeSnapshot && spacesSourceSnapshot
      ? createHomeRuntime(resolvedHomeSnapshot, projectedSurfaces, {
          referenceDate: now,
          spacesSnapshot: spacesSourceSnapshot,
          today: todayDay,
        })
      : null,
    [
      now,
      projectedSurfaces,
      resolvedHomeSnapshot?.notifications,
      resolvedHomeSnapshot?.quickThoughts,
      spacesSourceSnapshot?.spaces,
      todayDay,
    ],
  );
  const homeRouteData = useMemo<HomeRouteDataState>(() => {
    if (appRuntime.isLoading && !resolvedHomeRuntime) {
      return { status: "loading" };
    }
    if (!resolvedHomeSnapshot || !spacesSourceSnapshot || !resolvedHomeRuntime) {
      return {
        status: "unavailable",
        description:
          reloadFailureDescription ??
          appRuntime.degradedSurfaces.find(
            (surface) => surface.surface === "home" || surface.surface === "spaces",
          )?.unavailableReason ??
          "Home is still loading.",
      };
    }
    return {
      status: "ready",
      runtime: resolvedHomeRuntime,
      sourceHomeSnapshot: resolvedHomeSnapshot,
      spacesSnapshot: spacesSourceSnapshot,
    };
  }, [
    appRuntime.degradedSurfaces,
    appRuntime.isLoading,
    reloadFailureDescription,
    resolvedHomeRuntime,
    resolvedHomeSnapshot,
    spacesSourceSnapshot,
  ]);
  const homeRuntime = homeRouteData.status === "ready" ? homeRouteData.runtime : null;
  const spacesSnapshot = homeRouteData.status === "ready" ? homeRouteData.spacesSnapshot : null;
  const streamRuntime = useStream(homeRuntime?.streamRecords ?? []);
  const todayItemsFor = useOperationalTodayItems();
  const homeSpaces = useMemo<HomeSpaceOverviewItem[]>(
    () =>
      (spacesSnapshot?.spaces ?? []).map((space) => ({
        ...shellSpaceFromReadModel(space),
        today: todayItemsFor(space.spaceId)
      })),
    [spacesSnapshot, todayItemsFor]
  );
  const streamSpaceOptions = useMemo(() => homeSpaces.map((space) => ({ id: space.id, label: space.name })), [homeSpaces]);
  const mutationTargets = useMemo<SharedSurfaceTargetOption[]>(
    () => buildHomeMutationTargets(spacesSnapshot),
    [spacesSnapshot]
  );

  const loadHomeRuntime = useCallback(async () => {
    setReloadFailureDescription(null);
    try {
      await appRuntime.refresh();
    } catch (error) {
      setReloadFailureDescription(
        publicFailureMessageFromUnknown(error) ?? HOME_RELOAD_FAILED_DESCRIPTION
      );
    }
  }, [appRuntime.refresh]);

  const operationalSurfaceStatus = useMemo<HomeOperationalSurfaceStatus>(() => {
    const readStates = (spacesSnapshot?.spaces ?? []).map((space) => ({
      name: space.name,
      readState: spaceOperationalSurfaceReadState(
        operationalSurfaces,
        operationalSurfaces.recordsForSpace(space.spaceId),
        operationalSurfaces.unavailableReasonBySpaceId[space.spaceId] ?? null
      )
    }));
    const namesIn = (...states: SpaceOperationalSurfaceReadState[]) =>
      readStates.filter((space) => states.includes(space.readState)).map((space) => space.name);
    const readingSpaceNames = namesIn("loading");
    const failedSpaceNames = namesIn("failed");
    const retry = failedSpaceNames.length > 0 ? operationalSurfaces.reload : null;
    if (namesIn("ready").length === 0) {
      if (readingSpaceNames.length > 0) {
        return { state: "loading" };
      }
      if (retry) {
        return { state: "failed", retry };
      }
    }
    if (!todayDay && todayDayRead.isError) {
      return { state: "failed", retry: () => void todayDayRead.refetch() };
    }
    if (!todayDay && todayDayRead.isLoading) {
      return { state: "loading" };
    }
    return {
      state: "ready",
      readingSpaceNames,
      unreadableSpaceNames: namesIn("failed", "unavailable"),
      retry
    };
  }, [operationalSurfaceSnapshot.spaces, operationalSurfaces, spacesSnapshot, todayDay, todayDayRead.isError, todayDayRead.isLoading, todayDayRead.refetch]);
  const homeSurfaceUnread = useMemo<SharedSurfaceUnreadNotice | null>(
    () =>
      operationalSurfaceStatus.state === "loading"
        ? { reading: true, copy: HOME_SURFACES_READING_COPY }
        : operationalSurfaceStatus.state === "failed"
          ? { reading: false, copy: HOME_SURFACES_FAILED_COPY }
          : null,
    [operationalSurfaceStatus.state]
  );
  const sharedSurfaceContext = useMemo<SharedSurfaceContext>(
    () => ({
      ...createSharedSurfaceContext(
        {
          kind: "home",
          scopeId: "home",
          defaultSpaceId: todayDay?.captureSpaceId ?? undefined,
          heading: "Home",
          emptyStateLabel: "Nothing here.",
          selectedItem
        },
        projectedSurfaces,
        homeSurfaceUnread
      ),
      mutationConfig: {
        targets: mutationTargets,
        mutate: operationalSurfaces.mutate,
        previewCapture
      }
    }),
    [homeSurfaceUnread, mutationTargets, operationalSurfaces.mutate, previewCapture, projectedSurfaces, selectedItem, todayDay?.captureSpaceId]
  );
  const sharedSurfaceRuntime = useSharedSurfaceRuntime(sharedSurfaceContext, calendarShown);

  return {
    homeRouteData,
    homeRuntime,
    reloadHomeRuntime: loadHomeRuntime,
    homeSpaces,
    sharedSurfaceRuntime,
    operationalSurfaceStatus,
    operationalSurfacesReady: !operationalSurfaces.isLoading,
    streamRuntime,
    streamSpaceOptions
  };
};

const buildHomeSurfaceLabels = (
  snapshot: QuerySpacesReadModelResponseDto | null
): Record<string, SharedOperationalSurfaceProjectionLabels> => {
  if (!snapshot) {
    return {};
  }

  const projectNamesBySpaceId = new Map<string, Record<string, string>>();
  for (const project of snapshot.projects) {
    const names = projectNamesBySpaceId.get(project.spaceId) ?? {};
    names[project.sourceProjectId] = project.name;
    projectNamesBySpaceId.set(project.spaceId, names);
  }

  return Object.fromEntries(
    snapshot.spaces.map((space) => [
      space.spaceId,
      {
        spaceName: space.name,
        projectNames: projectNamesBySpaceId.get(space.spaceId) ?? {}
      }
    ])
  );
};

const buildHomeMutationTargets = (
  snapshot: QuerySpacesReadModelResponseDto | null
): SharedSurfaceTargetOption[] => {
  if (!snapshot) {
    return [];
  }

  const spaceNameById = new Map(snapshot.spaces.map((space) => [space.spaceId, space.name]));
  const targets: SharedSurfaceTargetOption[] = snapshot.spaces.map((space) => ({
    id: `${space.spaceId}:space`,
    label: space.name,
    spaceId: space.spaceId,
    sourceProjectId: null
  }));

  for (const project of snapshot.projects) {
    if (!project.isAccessible) {
      continue;
    }
    const spaceName = spaceNameById.get(project.spaceId) ?? "Space";
    targets.push({
      id: `${project.spaceId}:${project.sourceProjectId}`,
      label: `${spaceName} / ${project.name}`,
      spaceId: project.spaceId,
      sourceProjectId: project.sourceProjectId
    });
  }

  return targets;
};
