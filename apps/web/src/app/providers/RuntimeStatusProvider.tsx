import type { AccountDeviceMutationResultDto } from "@facets/contracts";
import { reportRuntimeError } from "../../platform/observability/reporter";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type ReactNode
} from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { usePlatform } from "../../platform/context";
import { facetsSounds } from "../../ui/sounds/facetsSounds";
import { blossomCornersMs } from "../shell/blossom/blossomFrame";
import {
  mapBackendStatusDto,
  LocalReminderStatesContext,
  type BackendCommandDto,
  type BackgroundStatusDto,
  type RelayReadinessDto,
  type RuntimeStatus
} from "../../platform/runtime";
import {
  lockedBootstrapQueryKeys,
  type LockedBootstrapStatus
} from "../../features/account-status";
import {
  clearAuthorityBoundQueryState,
  setQueryDataForAuthorityGeneration
} from "./query";
import { runtimeQueryKeys, syncActivityQueryKey } from "../../platform/runtime";
import {
  backgroundUnavailableFailure,
  relayUnavailableFailure,
  unreasonedFailure,
  type FailureMeaning
} from "../../platform/failures";
import { SyncActivityAnnouncer } from "../bootstrap/SyncActivityAnnouncer";
import { invalidateHostReadModelQueries } from "../host-changes/queryInvalidation";
import {
  discardUnconfirmedYdocSavesOnAuthorityLoss,
  settlePendingYdocSavesBeforeClose
} from "../../platform/runtime/yjs/opaqueYdocPersistence";

interface RuntimeStatusContextValue {
  backgroundStatus: BackgroundStatusDto | null;
  backgroundFailure: FailureMeaning | null;
  errorMessage: string | null;
  isLoading: boolean;
  lockedBootstrapErrorMessage: string | null;
  lockedBootstrapIsLoading: boolean;
  lockedBootstrapStatus: LockedBootstrapStatus | null;
  lock: () => Promise<BackendCommandDto>;
  refreshLockedBootstrapStatus: () => Promise<void>;
  refreshStatus: () => Promise<void>;
  requestBootstrapRecovery: () => Promise<BackendCommandDto>;
  requestLinkThisDevice?: () => Promise<AccountDeviceMutationResultDto | undefined>;
  requestSetAside: () => Promise<BackendCommandDto>;
  requestStartOver: () => Promise<BackendCommandDto>;
  requestMoveHere: () => Promise<BackendCommandDto>;
  relayStatus: RelayReadinessDto | null;
  runtimeStatus: RuntimeStatus | null;
  unlock: () => Promise<BackendCommandDto>;
}

const RuntimeStatusContext = createContext<RuntimeStatusContextValue | null>(null);

export const RuntimeStatusProvider = ({ children, waitForEverySave = false }: { children: ReactNode; waitForEverySave?: boolean }) => {
  const { accountAdapter, runtimeAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const authorityUnavailableRef = useRef<boolean | null>(null);
  const authorityGenerationRef = useRef<number | null>(null);
  const backendQuery = useQuery({
    queryKey: runtimeQueryKeys.backend,
    queryFn: async () => {
      const next = await runtimeAdapter.getBackendStatus();
      const current = queryClient.getQueryData<RuntimeStatus>(runtimeQueryKeys.backend);
      return current && next.authorityGeneration < current.authorityGeneration ? current : next;
    }
  });
  useEffect(() => {
    let disposed = false;
    let unsubscribe = () => {};
    void runtimeAdapter.subscribeBackgroundStatus((status) => {
      if (!disposed) setQueryDataForAuthorityGeneration(queryClient, status.authorityGeneration, runtimeQueryKeys.background, status);
    }).then((stop) => { if (disposed) stop(); else unsubscribe = stop; }).catch((error: unknown) => { if (!disposed) reportRuntimeError("background-status-subscription", error); });
    return () => { disposed = true; unsubscribe(); };
  }, [runtimeAdapter, queryClient]);
  const backgroundQuery = useQuery({
    queryKey: runtimeQueryKeys.background,
    queryFn: () => runtimeAdapter.getBackgroundStatus()
  });
  const relayQuery = useQuery({
    queryKey: runtimeQueryKeys.relay,
    queryFn: () => runtimeAdapter.getRelayStatus()
  });
  const lockedBootstrapQuery = useQuery<LockedBootstrapStatus>({
    queryKey: lockedBootstrapQueryKeys.status,
    queryFn: () => accountAdapter.queryLockedStatus(),
    enabled: backendQuery.data?.locked === true
  });

  const applyAuthorityBoundary = useCallback(
    (status: RuntimeStatus) => {
      const unavailable = authorityUnavailable(status);
      const generationChanged =
        authorityGenerationRef.current !== null &&
        authorityGenerationRef.current !== status.authorityGeneration;
      if ((unavailable && authorityUnavailableRef.current !== true) || generationChanged) {
        clearAuthorityBoundQueryState(queryClient);
        if (status.localStore.state !== "open") {
          discardUnconfirmedYdocSavesOnAuthorityLoss();
        }
      }
      authorityUnavailableRef.current = unavailable;
      if (authorityGenerationRef.current !== null || !status.locked) {
        authorityGenerationRef.current = status.authorityGeneration;
      }
    },
    [queryClient]
  );

  const applyBackendStatus = useCallback(
    (status: RuntimeStatus): boolean => {
      if (
        !setQueryDataForAuthorityGeneration(
          queryClient,
          status.authorityGeneration,
          runtimeQueryKeys.backend,
          status
        )
      ) {
        return false;
      }
      applyAuthorityBoundary(status);
      return true;
    },
    [applyAuthorityBoundary, queryClient]
  );

  useEffect(() => {
    if (backendQuery.data) {
      applyAuthorityBoundary(backendQuery.data);
    }
  }, [applyAuthorityBoundary, backendQuery.data]);

  const locked = backendQuery.data?.locked;
  const wasLocked = useRef(locked);
  useEffect(() => facetsSounds.prepare(blossomCornersMs), []);
  useEffect(() => {
    if (locked === undefined) return;
    if (wasLocked.current !== undefined && wasLocked.current !== locked) facetsSounds.play(locked ? "lock" : "unlock");
    wasLocked.current = locked;
  }, [locked]);

  const refreshStatus = useCallback(async () => {
    await Promise.allSettled([
      queryClient.refetchQueries({
        queryKey: runtimeQueryKeys.backend,
        exact: true
      }),
      queryClient.refetchQueries({
        queryKey: runtimeQueryKeys.background,
        exact: true
      }),
      queryClient.refetchQueries({
        queryKey: runtimeQueryKeys.relay,
        exact: true
      })
    ]);
  }, [queryClient]);
  const refreshSupportingStatus = useCallback(async () => {
    await Promise.allSettled([
      queryClient.refetchQueries({
        queryKey: runtimeQueryKeys.background,
        exact: true
      }),
      queryClient.refetchQueries({
        queryKey: runtimeQueryKeys.relay,
        exact: true
      })
    ]);
  }, [queryClient]);
  const applyCommandBackendStatus = useCallback(
    (response: BackendCommandDto) => {
      applyBackendStatus(mapBackendStatusDto(response.backend));
    },
    [applyBackendStatus]
  );
  const refreshLockedBootstrapStatus = useCallback(async () => {
    await queryClient.refetchQueries({
      queryKey: lockedBootstrapQueryKeys.status,
      exact: true
    });
  }, [queryClient]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => {};

    void runtimeAdapter
      .subscribeRuntimeStatus((event) => {
        if (disposed) {
          return;
        }

        const nextRuntimeStatus = mapBackendStatusDto(event.backend);
        if (!applyBackendStatus(nextRuntimeStatus)) {
          return;
        }
        setQueryDataForAuthorityGeneration(
          queryClient,
          nextRuntimeStatus.authorityGeneration,
          runtimeQueryKeys.background,
          event.background
        );
        void invalidateHostReadModelQueries(queryClient, [
          runtimeQueryKeys.relay,
          syncActivityQueryKey,
          lockedBootstrapQueryKeys.status
        ]);
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }

        unsubscribe = nextUnsubscribe;
      })
      .catch((error) => {
        if (disposed) {
          return;
        }

        reportRuntimeError("runtime-status-subscription", error);
      });

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [applyBackendStatus, queryClient, runtimeAdapter]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => {};
    void runtimeAdapter
      .subscribeFlushPendingSaves((requestId) => {
        void settlePendingYdocSavesBeforeClose(!waitForEverySave).then(() => runtimeAdapter.confirmPendingSavesFlushed(requestId));
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }
        unsubscribe = nextUnsubscribe;
      });
    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [runtimeAdapter, waitForEverySave]);

  const lockMutation = useMutation({
    mutationFn: () => runtimeAdapter.lock(),
    onSuccess: async (response) => {
      applyCommandBackendStatus(response);
      await refreshSupportingStatus();
    }
  });
  const unlockMutation = useMutation({
    mutationFn: () => runtimeAdapter.unlock(),
    onSuccess: async (response) => {
      applyCommandBackendStatus(response);
      await refreshSupportingStatus();
    }
  });
  const recoveryMutation = useMutation({
    mutationFn: () => runtimeAdapter.recoverBootstrap(),
    onSuccess: async (response) => {
      applyCommandBackendStatus(response);
      await refreshSupportingStatus();
    }
  });
  const linkThisDeviceMutation = useMutation({
    mutationFn: async () => runtimeAdapter.linkThisDevice?.(),
    onSuccess: async () => {
      await refreshStatus();
    }
  });
  const setAsideMutation = useMutation({
    mutationFn: () => runtimeAdapter.setAside(),
  });
  const startOverMutation = useMutation({
    mutationFn: () => runtimeAdapter.startOver(),
  });
  const moveHereMutation = useMutation({
    mutationFn: () => runtimeAdapter.moveHere(),
  });

  const statusFailure = backendQuery.error;
  const errorMessage = statusFailure
    ? statusFailure instanceof Error
      ? statusFailure.message
      : "Runtime status is unavailable."
    : null;
  const runtimeStatus = backendQuery.data ?? null;
  const backgroundStatus = backgroundQuery.data ?? null;
  const relayStatus = relayQuery.isError ? null : relayQuery.data ?? null;
  const backgroundReason = backgroundStatus?.authorityGeneration === runtimeStatus?.authorityGeneration
    ? backgroundStatus?.unavailableReason : null;
  const relayReason = runtimeStatus?.sync.unavailableReason ?? relayStatus?.unavailableReason;
  const backgroundFailure = useMemo(() => {
    const failures = [
      backgroundQuery.isError ? unreasonedFailure("Facets couldn't check background activity.")
        : backgroundReason ? backgroundUnavailableFailure(backgroundReason) : null,
      relayQuery.isError ? unreasonedFailure("Facets couldn't check the connection.")
        : relayReason ? relayUnavailableFailure(relayReason) : null,
    ];
    return failures.find((failure) => failure?.disposition === "act")
      ?? failures.find((failure) => failure !== null) ?? null;
  }, [backgroundQuery.isError, backgroundReason, relayQuery.isError, relayReason]);
  const lockedBootstrapStatus = lockedBootstrapQuery.data ?? null;
  const lockedBootstrapErrorMessage =
    backendQuery.data?.locked === true && lockedBootstrapQuery.error
      ? lockedBootstrapQuery.error instanceof Error
        ? lockedBootstrapQuery.error.message
        : "Local account bootstrap status is unavailable."
      : null;
  const lockedBootstrapIsLoading =
    backendQuery.data?.locked === true &&
    !lockedBootstrapStatus &&
    lockedBootstrapQuery.isPending;
  const isLoading =
    (!runtimeStatus && backendQuery.isPending) ||
    (!backgroundStatus && backgroundQuery.isPending);

  const value = useMemo<RuntimeStatusContextValue>(
    () => ({
      backgroundStatus,
      backgroundFailure,
      errorMessage,
      isLoading,
      lockedBootstrapErrorMessage,
      lockedBootstrapIsLoading,
      lockedBootstrapStatus,
      lock: () => lockMutation.mutateAsync(),
      refreshLockedBootstrapStatus,
      refreshStatus,
      requestBootstrapRecovery: () => recoveryMutation.mutateAsync(),
      requestLinkThisDevice: () => linkThisDeviceMutation.mutateAsync(),
      requestSetAside: () => setAsideMutation.mutateAsync(),
      requestStartOver: () => startOverMutation.mutateAsync(),
      requestMoveHere: () => moveHereMutation.mutateAsync(),
      relayStatus,
      runtimeStatus,
      unlock: unlockMutation.mutateAsync
    }),
    [
      backgroundStatus,
      backgroundFailure,
      errorMessage,
      isLoading,
      lockedBootstrapErrorMessage,
      lockedBootstrapIsLoading,
      lockedBootstrapStatus,
      lockMutation,
      refreshLockedBootstrapStatus,
      recoveryMutation,
      refreshStatus,
      setAsideMutation,
      startOverMutation,
      moveHereMutation,
      relayStatus,
      runtimeStatus,
      unlockMutation
    ]
  );

  return (
    <RuntimeStatusContext.Provider value={value}>
      <LocalReminderStatesContext.Provider value={runtimeStatus?.localStoreOpen && !runtimeStatus.locked && !runtimeStatus.workspaceGrantRevoked && backgroundStatus?.authorityGeneration === runtimeStatus.authorityGeneration && !backgroundStatus.unavailableReason ? backgroundStatus.reminderStates : null}>
        {children}
        <SyncActivityAnnouncer />
      </LocalReminderStatesContext.Provider>
    </RuntimeStatusContext.Provider>
  );
};

const authorityUnavailable = (status: RuntimeStatus): boolean =>
  status.locked || status.workspaceGrantRevoked || status.state === "error";

export const useRuntimeStatus = (): RuntimeStatusContextValue => {
  const context = useContext(RuntimeStatusContext);

  if (!context) {
    throw new Error("RuntimeStatusProvider is required.");
  }

  return context;
};
