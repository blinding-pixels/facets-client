import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useCallback, useMemo, useState, useSyncExternalStore } from "react";
import { deviceTimeZone } from "../../../domains/date-time";
import { usePlatform } from "../../../platform/context";
import { useWallClock } from "../../../platform/runtime";
import { operationalDayQueryKeys } from "../queryKeys";
import {
  spaceOperationalSurfaceReadState,
  useSpaceOperationalSurfacesRuntime,
  type SpaceOperationalSurfaceReadState
} from "./SpaceOperationalSurfacesProvider";

export type OperationalTodayItems =
  | { readonly readState: "ready"; readonly count: number }
  | { readonly readState: Exclude<SpaceOperationalSurfaceReadState, "ready"> };

const countKey = (spaceId: string, sourceProjectId?: string): string =>
  sourceProjectId === undefined ? spaceId : JSON.stringify([spaceId, sourceProjectId]);

export const useOperationalTodayDay = () => {
  const { sharedSurfacesAdapter: adapter } = usePlatform();
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const revision = useSyncExternalStore(surfaces.subscribeAll, surfaces.allRevision, surfaces.allRevision);
  const [changes, setChanges] = useState("");
  const changeInstants = useMemo(() => () => (changes ? [Date.parse(changes)] : []), [changes]);
  const now = useWallClock(changeInstants).getTime();
  const { spaceIds, isLoading } = surfaces;
  const day = useQuery({
    enabled: spaceIds.length > 0 && !isLoading,
    placeholderData: keepPreviousData,
    queryKey: [...operationalDayQueryKeys.all, { spaceIds, revision, now }],
    queryFn: async () => ({
      spaceIds: new Set(spaceIds),
      today: await adapter.loadDay({ spaceIds: [...spaceIds], deviceTimeZone: deviceTimeZone(), range: { kind: "today" } })
    })
  });
  const nextChanges = day.data?.today.changesAt ?? "";
  if (nextChanges !== changes) {
    setChanges(nextChanges);
  }
  return day;
};

const useOperationalToday = (): ((spaceId: string, sourceProjectId?: string) => OperationalTodayItems) => {
  const surfaces = useSpaceOperationalSurfacesRuntime();
  const { isLoading, loadFailed, recordsForSpace, unavailableReasonForSpace } = surfaces;
  const day = useOperationalTodayDay();
  const counts = useMemo(() => {
    const counts = new Map<string, number>();
    const add = (key: string) => counts.set(key, (counts.get(key) ?? 0) + 1);
    for (const item of day.data?.today.days[0]?.items ?? []) {
      if (item.open) {
        add(countKey(item.spaceId));
        if (item.sourceProjectId) {
          add(countKey(item.spaceId, item.sourceProjectId));
        }
      }
    }
    return counts;
  }, [day.data]);
  const read = day.data?.spaceIds;
  const failed = day.isError;
  return useCallback(
    (spaceId: string, sourceProjectId?: string): OperationalTodayItems => {
      const readState = spaceOperationalSurfaceReadState(
        { isLoading, loadFailed },
        recordsForSpace(spaceId),
        unavailableReasonForSpace(spaceId)
      );
      if (readState !== "ready") {
        return { readState };
      }
      if (!read?.has(spaceId)) {
        return { readState: failed ? "failed" : "loading" };
      }
      return { readState, count: counts.get(countKey(spaceId, sourceProjectId)) ?? 0 };
    },
    [counts, failed, isLoading, loadFailed, read, recordsForSpace, unavailableReasonForSpace]
  );
};

export const useOperationalTodayItems = (): ((spaceId: string) => OperationalTodayItems) => {
  const today = useOperationalToday();
  return useCallback((spaceId: string) => today(spaceId), [today]);
};

export const useSpaceOperationalTodayItems = (
  spaceId: string
): ((sourceProjectId: string) => OperationalTodayItems) => {
  const today = useOperationalToday();
  return useCallback((sourceProjectId: string) => today(spaceId, sourceProjectId), [spaceId, today]);
};

export const operationalTodayItemsLabel = (items: OperationalTodayItems): string | null => {
  switch (items.readState) {
    case "ready":
      return items.count === 0 ? "Nothing today" : `${items.count} today`;
    case "loading":
      return null;
    case "failed":
      return "Couldn't read today";
    case "unavailable":
      return "Today unavailable";
  }
};
