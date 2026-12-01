import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type Dispatch,
  type MutableRefObject,
  type SetStateAction,
} from "react";
import {
  isCurrentSyncLink,
  runSyncLinkFlow,
  type StartSyncLinkFlow,
  type SyncLinkFlowOperations,
  type SyncLinkFlowOutcome,
  type SyncLinkFlowState,
} from "../../features/sync-link";

interface UseAccountSyncLinkFlowParams extends SyncLinkFlowOperations {
  flushDeferredRuntimeRefresh: () => Promise<void>;
  resetSyncLinkMutations: () => void;
  setErrorMessage: Dispatch<SetStateAction<string | null>>;
  syncLinkInFlightRef: MutableRefObject<boolean>;
}

interface AccountSyncLinkFlowController {
  cancelSyncLinkFlow: () => void;
  startSyncLinkFlow: StartSyncLinkFlow;
  syncLinkFlow: SyncLinkFlowState;
}

export const useAccountSyncLinkFlow = ({
  flushDeferredRuntimeRefresh,
  openSyncLink,
  pollSyncLinkOutcome,
  resetSyncLinkMutations,
  setErrorMessage,
  subscribeSyncLinkChanges,
  syncLinkInFlightRef,
}: UseAccountSyncLinkFlowParams): AccountSyncLinkFlowController => {
  const providerMountedRef = useRef(true);
  const syncLinkAbortRef = useRef<AbortController | null>(null);
  const [syncLinkFlow, setSyncLinkFlow] = useState<SyncLinkFlowState>({
    inFlight: false,
    challenge: null,
    outcome: null,
  });

  useEffect(() => {
    providerMountedRef.current = true;
    return () => {
      providerMountedRef.current = false;
      syncLinkAbortRef.current?.abort();
      syncLinkAbortRef.current = null;
      syncLinkInFlightRef.current = false;
      resetSyncLinkMutations();
    };
  }, [resetSyncLinkMutations, syncLinkInFlightRef]);

  const finishSyncLinkFlow = useCallback(
    async (
      syncLinkAbort: AbortController,
      outcome: SyncLinkFlowOutcome,
    ): Promise<SyncLinkFlowOutcome> => {
      if (syncLinkAbortRef.current !== syncLinkAbort) {
        return { status: "cancelled" };
      }
      syncLinkAbortRef.current = null;
      syncLinkInFlightRef.current = false;
      if (providerMountedRef.current) {
        setSyncLinkFlow({
          inFlight: false,
          challenge: outcome.status === "completed" ? outcome.challenge : null,
          outcome,
        });
      }
      resetSyncLinkMutations();
      await flushDeferredRuntimeRefresh();
      return outcome;
    },
    [flushDeferredRuntimeRefresh, resetSyncLinkMutations, syncLinkInFlightRef],
  );

  const cancelSyncLinkFlow = useCallback(() => {
    syncLinkAbortRef.current?.abort();
    syncLinkAbortRef.current = null;
    syncLinkInFlightRef.current = false;
    if (providerMountedRef.current) {
      setSyncLinkFlow({
        inFlight: false,
        challenge: null,
        outcome: { status: "cancelled" },
      });
    }
    resetSyncLinkMutations();
    void flushDeferredRuntimeRefresh();
  }, [flushDeferredRuntimeRefresh, resetSyncLinkMutations, syncLinkInFlightRef]);

  const startSyncLinkFlow = useCallback<StartSyncLinkFlow>(
    async ({ openRequest, onChallengeReady }) => {
      if (!providerMountedRef.current) {
        return { status: "cancelled" };
      }

      syncLinkAbortRef.current?.abort();
      resetSyncLinkMutations();
      const syncLinkAbort = new AbortController();
      syncLinkAbortRef.current = syncLinkAbort;
      syncLinkInFlightRef.current = true;
      setSyncLinkFlow({
        inFlight: true,
        challenge: null,
        outcome: null,
      });

      try {
        const outcome = await runSyncLinkFlow({
          openRequest,
          openSyncLink,
          pollSyncLinkOutcome,
          signal: syncLinkAbort.signal,
          subscribeSyncLinkChanges,
          onChallengeReady: (challenge) => {
            if (!isCurrentSyncLink(syncLinkAbortRef, syncLinkAbort)) {
              return;
            }
            setSyncLinkFlow({
              inFlight: true,
              challenge,
              outcome: null,
            });
            onChallengeReady?.(challenge);
          },
        });
        return finishSyncLinkFlow(syncLinkAbort, outcome);
      } catch {
        if (!isCurrentSyncLink(syncLinkAbortRef, syncLinkAbort)) {
          return { status: "cancelled" };
        }
        setErrorMessage("Couldn't turn on sync.");
        return finishSyncLinkFlow(syncLinkAbort, {
          status: "unavailable",
          reason: null,
        });
      }
    },
    [
      finishSyncLinkFlow,
      openSyncLink,
      pollSyncLinkOutcome,
      resetSyncLinkMutations,
      setErrorMessage,
      subscribeSyncLinkChanges,
      syncLinkInFlightRef,
    ],
  );

  return {
    cancelSyncLinkFlow,
    startSyncLinkFlow,
    syncLinkFlow,
  };
};
