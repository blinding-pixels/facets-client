import { reportOperationalSaveRefusal, reportRuntimeError } from "../../../platform/observability/reporter";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type {
  SpaceOperationalMutationDto,
  SpaceOperationalRecordsDto,
  SpaceOperationalSurfaceDto,
  SpaceRefusalReasonDto
} from "@facets/contracts";
import { usePlatform } from "../../../platform/context";
import { sharedSurfaceQueryKeys, type SharedSurfaceQueryScope } from "../queryKeys";
import {
  createOperationalSurfacePersistence,
  type OperationalSurfacePersistence
} from "./operationalSurfacePersistence";

export type SpaceOperationalMutationStatus = "applied" | "denied" | "unavailable";

export interface SpaceOperationalMutationOutcome {
  readonly status: SpaceOperationalMutationStatus;
  readonly unavailableReason: SpaceRefusalReasonDto | null;
}

export interface SpaceDraft {
  readonly text: string;
  readonly revision: number;
}

export interface SpaceOperationalRecords {
  readonly spaceId: string;
  readonly records: SpaceOperationalRecordsDto;
}

export interface SpaceOperationalSurfacesRuntime {
  readonly allSpaces: () => readonly SpaceOperationalRecords[];
  readonly draftsForSpace: (spaceId: string) => Map<string, SpaceDraft> | null;
  readonly isLoading: boolean;
  readonly loadFailed: boolean;
  readonly reload: () => void;
  readonly spaceIds: readonly string[];
  readonly unavailableReasonBySpaceId: Readonly<Record<string, SpaceRefusalReasonDto>>;
  readonly allRevision: () => number;
  readonly spaceRevision: (spaceId: string) => number;
  readonly recordsForSpace: (spaceId: string) => SpaceOperationalRecords | null;
  readonly unavailableReasonForSpace: (spaceId: string) => SpaceRefusalReasonDto | null;
  readonly subscribeAll: (observer: () => void) => () => void;
  readonly subscribeSpace: (spaceId: string, observer: () => void) => () => void;
  readonly mutate: (
    spaceId: string,
    mutation: SpaceOperationalMutationDto
  ) => Promise<SpaceOperationalMutationOutcome>;
}

interface UseSpaceOperationalSurfacesOptions {
  readonly queryScope: SharedSurfaceQueryScope | null;
  readonly spaceIds: readonly string[];
  readonly retractedAtBySpaceId: Readonly<Record<string, number>>;
}

interface SpaceOperationalBinding {
  current: SpaceOperationalRecords;
  version: string | null;
  acceptedEpoch: number | null;
  disposed: boolean;
  readonly drafts: Map<string, SpaceDraft>;
  readonly loadedAt: number;
  readonly persistence: OperationalSurfacePersistence;
}

const sameUnavailableReasons = (
  left: Record<string, SpaceRefusalReasonDto>,
  right: Record<string, SpaceRefusalReasonDto>
): boolean => {
  const leftKeys = Object.keys(left);
  return (
    leftKeys.length === Object.keys(right).length &&
    leftKeys.every((key) => left[key] === right[key])
  );
};

const surfaceRecords = (surface: SpaceOperationalSurfaceDto): SpaceOperationalRecords => ({
  spaceId: surface.spaceId,
  records: surface.records ?? { tasks: [], events: [], reminders: [], schemaVersion: 1 }
});

const supersedes = (binding: SpaceOperationalBinding, surface: SpaceOperationalSurfaceDto): boolean => {
  if (surface.acceptedEpoch !== binding.acceptedEpoch) {
    return true;
  }
  if (surface.version === null || surface.version === binding.version) {
    return false;
  }
  return binding.version === null || BigInt(surface.version) > BigInt(binding.version);
};

export const useSpaceOperationalSurfaces = ({
  queryScope,
  spaceIds,
  retractedAtBySpaceId
}: UseSpaceOperationalSurfacesOptions): SpaceOperationalSurfacesRuntime => {
  const { sharedSurfacesAdapter: adapter } = usePlatform();
  const spaceIdsKey = JSON.stringify(Array.from(new Set(spaceIds)).sort());
  const requestedSpaceIds = useMemo(() => JSON.parse(spaceIdsKey) as string[], [spaceIdsKey]);
  const requestedSpaceIdsRef = useRef(requestedSpaceIds);
  requestedSpaceIdsRef.current = requestedSpaceIds;
  const bindingsRef = useRef(new Map<string, SpaceOperationalBinding>());
  const allRevisionRef = useRef(0);
  const allObserversRef = useRef(new Set<() => void>());
  const spaceRevisionsRef = useRef(new Map<string, number>());
  const spaceObserversRef = useRef(new Map<string, Set<() => void>>());
  const [, setCollectionRevision] = useState(0);
  const [unavailableReasonBySpaceId, setUnavailableReasonBySpaceId] = useState<
    Record<string, SpaceRefusalReasonDto>
  >({});

  const notifySpaceChanged = useCallback((spaceId: string) => {
    allRevisionRef.current += 1;
    spaceRevisionsRef.current.set(spaceId, (spaceRevisionsRef.current.get(spaceId) ?? 0) + 1);
    for (const observer of spaceObserversRef.current.get(spaceId) ?? []) {
      observer();
    }
    for (const observer of allObserversRef.current) {
      observer();
    }
  }, []);

  const closeBinding = useCallback(
    (spaceId: string, binding: SpaceOperationalBinding): void => {
      if (bindingsRef.current.get(spaceId) !== binding) {
        return;
      }
      binding.disposed = true;
      binding.drafts.clear();
      void binding.persistence.detach();
      bindingsRef.current.delete(spaceId);
      notifySpaceChanged(spaceId);
    },
    [notifySpaceChanged]
  );

  const showSurface = useCallback(
    (binding: SpaceOperationalBinding, surface: SpaceOperationalSurfaceDto): void => {
      if (binding.disposed || surface.unavailableReason !== null || !supersedes(binding, surface)) {
        return;
      }
      binding.current = surfaceRecords(surface);
      binding.version = surface.version;
      binding.acceptedEpoch = surface.acceptedEpoch;
      notifySpaceChanged(surface.spaceId);
    },
    [notifySpaceChanged]
  );

  const openBinding = useCallback(
    (surface: SpaceOperationalSurfaceDto, loadedAt: number): SpaceOperationalBinding => {
      const spaceId = surface.spaceId;
      const binding: SpaceOperationalBinding = {
        current: surfaceRecords(surface),
        version: surface.version,
        acceptedEpoch: surface.acceptedEpoch,
        disposed: false,
        drafts: new Map(),
        loadedAt,
        persistence: createOperationalSurfacePersistence({
          adapter,
          spaceId,
          onDiscarded: () => {
            closeBinding(spaceId, binding);
            setCollectionRevision((current) => current + 1);
          }
        })
      };
      return binding;
    },
    [adapter, closeBinding]
  );

  const applyAuthoritativeSurfaces = useCallback(
    (surfaces: readonly SpaceOperationalSurfaceDto[], loadedAt: number) => {
      const bindings = bindingsRef.current;
      const mounted = new Set(requestedSpaceIds);
      const availableBySpaceId = new Map<string, SpaceOperationalSurfaceDto>();
      const nextUnavailable: Record<string, SpaceRefusalReasonDto> = {};
      for (const surface of surfaces) {
        if (!mounted.has(surface.spaceId)) {
          continue;
        }
        if (surface.unavailableReason) {
          nextUnavailable[surface.spaceId] = surface.unavailableReason;
          continue;
        }
        availableBySpaceId.set(surface.spaceId, surface);
      }

      let collectionChanged = false;
      for (const [spaceId, binding] of bindings) {
        if (availableBySpaceId.has(spaceId)) {
          continue;
        }
        if (nextUnavailable[spaceId]) {
          binding.persistence.discardUnconfirmed();
        }
        closeBinding(spaceId, binding);
        collectionChanged = true;
      }

      for (const [spaceId, surface] of availableBySpaceId) {
        let existing = bindings.get(spaceId);
        const retractedAt = retractedAtBySpaceId[spaceId];
        if (existing && retractedAt !== undefined && existing.loadedAt < retractedAt) {
          closeBinding(spaceId, existing);
          existing = undefined;
          collectionChanged = true;
        }
        if (retractedAt !== undefined && loadedAt < retractedAt) {
          continue;
        }
        if (existing) {
          showSurface(existing, surface);
          continue;
        }
        bindings.set(spaceId, openBinding(surface, loadedAt));
        notifySpaceChanged(spaceId);
        collectionChanged = true;
      }

      setUnavailableReasonBySpaceId((current) =>
        sameUnavailableReasons(current, nextUnavailable) ? current : nextUnavailable
      );
      if (collectionChanged) {
        setCollectionRevision((current) => current + 1);
      }
    },
    [closeBinding, notifySpaceChanged, openBinding, requestedSpaceIds, retractedAtBySpaceId, showSurface]
  );

  const query = useQuery({
    enabled: queryScope !== null && requestedSpaceIds.length > 0,
    queryFn: () => adapter.loadSurfaces({ spaceIds: requestedSpaceIds }),
    queryKey: queryScope
      ? [...sharedSurfaceQueryKeys.scope(queryScope), { spaceIds: requestedSpaceIds }]
      : sharedSurfaceQueryKeys.inactive
  });
  const surfaces = query.data?.surfaces;
  const surfacesLoadedAt = query.dataUpdatedAt;

  const [appliedProjection, setAppliedProjection] = useState<{
    surfaces: typeof surfaces;
    apply: typeof applyAuthoritativeSurfaces;
  } | null>(null);

  useEffect(() => {
    if (surfaces) {
      applyAuthoritativeSurfaces(surfaces, surfacesLoadedAt);
      setAppliedProjection({ surfaces, apply: applyAuthoritativeSurfaces });
    }
  }, [applyAuthoritativeSurfaces, surfaces, surfacesLoadedAt]);

  useEffect(() => {
    const bindings = bindingsRef.current;
    return () => {
      for (const binding of bindings.values()) {
        binding.disposed = true;
        binding.drafts.clear();
        void binding.persistence.detach();
      }
      bindings.clear();
    };
  }, []);

  const allSpaces = useCallback(
    () =>
      requestedSpaceIdsRef.current
        .map((spaceId) => bindingsRef.current.get(spaceId)?.current)
        .filter((space): space is SpaceOperationalRecords => Boolean(space)),
    []
  );
  const allRevision = useCallback(() => allRevisionRef.current, []);
  const spaceRevision = useCallback(
    (spaceId: string) => spaceRevisionsRef.current.get(spaceId) ?? 0,
    []
  );
  const recordsForSpace = useCallback(
    (spaceId: string) => bindingsRef.current.get(spaceId)?.current ?? null,
    []
  );
  const draftsForSpace = useCallback(
    (spaceId: string) => bindingsRef.current.get(spaceId)?.drafts ?? null,
    []
  );
  const refetchSurfaces = query.refetch;
  const reload = useCallback(() => {
    void refetchSurfaces();
  }, [refetchSurfaces]);
  const unavailableReasonForSpace = useCallback(
    (spaceId: string) => unavailableReasonBySpaceId[spaceId] ?? null,
    [unavailableReasonBySpaceId]
  );
  const subscribeAll = useCallback((observer: () => void) => {
    allObserversRef.current.add(observer);
    return () => allObserversRef.current.delete(observer);
  }, []);
  const subscribeSpace = useCallback((spaceId: string, observer: () => void) => {
    const observers = spaceObserversRef.current.get(spaceId) ?? new Set<() => void>();
    observers.add(observer);
    spaceObserversRef.current.set(spaceId, observers);
    return () => {
      observers.delete(observer);
      if (observers.size === 0) {
        spaceObserversRef.current.delete(spaceId);
      }
    };
  }, []);

  const mutate = useCallback(
    async (
      spaceId: string,
      mutation: SpaceOperationalMutationDto
    ): Promise<SpaceOperationalMutationOutcome> => {
      const binding = bindingsRef.current.get(spaceId);
      if (!binding) {
        return {
          status: "unavailable",
          unavailableReason: unavailableReasonBySpaceId[spaceId] ?? null
        };
      }
      let result;
      try {
        result = await binding.persistence.apply(mutation);
      } catch (error: unknown) {
        reportRuntimeError("operational-surface-save-request", error);
        return { status: "unavailable", unavailableReason: null };
      }
      switch (result.status) {
        case "applied":
        case "applied-noop":
        case "replayed":
          if (result.surface) {
            showSurface(binding, result.surface);
          }
          return { status: "applied", unavailableReason: null };
        case "refused":
          return { status: "denied", unavailableReason: null };
        case "denied":
        case "unavailable":
          reportOperationalSaveRefusal(result.status, result.unavailableReason);
          return { status: result.status, unavailableReason: result.unavailableReason };
      }
    },
    [showSurface, unavailableReasonBySpaceId]
  );

  const isLoading = queryScope !== null && requestedSpaceIds.length > 0 && (
    query.isPending ||
    (surfaces !== undefined && (appliedProjection === null || appliedProjection.apply !== applyAuthoritativeSurfaces))
  );
  const loadFailed = query.isError && surfaces === undefined;
  const inScope = queryScope !== null;
  const spaceIdsInScope = useMemo(() => (inScope ? requestedSpaceIds : []), [inScope, requestedSpaceIds]);

  return useMemo(
    () => ({
      allSpaces,
      draftsForSpace,
      isLoading,
      loadFailed,
      reload,
      spaceIds: spaceIdsInScope,
      unavailableReasonBySpaceId,
      allRevision,
      spaceRevision,
      recordsForSpace,
      unavailableReasonForSpace,
      subscribeAll,
      subscribeSpace,
      mutate
    }),
    [
      allSpaces,
      draftsForSpace,
      isLoading,
      loadFailed,
      reload,
      spaceIdsInScope,
      unavailableReasonBySpaceId,
      allRevision,
      spaceRevision,
      recordsForSpace,
      unavailableReasonForSpace,
      subscribeAll,
      subscribeSpace,
      mutate
    ]
  );
};
