import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useRef,
  type ReactNode
} from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type {
  AccountBootstrapStatusDto,
  CancelProfileAvatarEditRequestDto,
  CommitProfileAvatarRequestDto,
  CreateSyncLinkChallengeRequestDto,
  PollSyncLinkOutcomeRequestDto,
  ProfileAvatarEditResultDto,
  RecoveryPhraseFlowResultDto,
  FirstRunStepDto,
  SaveProfileRegistrationIntentRequestDto,
} from "@facets/contracts";
import { usePlatform } from "../../platform/context";
import type { BackendCommandDto } from "../../platform/runtime";
import { formatSyncLinkUnavailableReason } from "../../features/sync-link";
import {
  type StartSyncLinkFlow,
  type SyncLinkFlowState,
} from "../../features/sync-link";
import { formatAccountUnavailableReason } from "./accountUnavailableReason";
import { useAccountSyncLinkFlow } from "./useAccountSyncLinkFlow";
import { useAccountStatusRefresh } from "./useAccountStatusRefresh";

export { formatAccountUnavailableReason } from "./accountUnavailableReason";

interface AccountStatusContextValue {
  accountStatus: AccountBootstrapStatusDto | null;
  beginBootstrap: (
    request: SaveProfileRegistrationIntentRequestDto
  ) => Promise<BackendCommandDto>;
  completeOnboardingProfile: (
    request: SaveProfileRegistrationIntentRequestDto,
    options?: { refresh?: boolean }
  ) => Promise<BackendCommandDto>;
  createUnlockKey: () => Promise<BackendCommandDto>;
  finishFirstRunStep: (step: FirstRunStepDto) => Promise<BackendCommandDto>;
  beginProfileAvatarEdit: () => Promise<ProfileAvatarEditResultDto>;
  beginProfileAvatarRecrop: () => Promise<ProfileAvatarEditResultDto>;
  commitProfileAvatar: (
    request: CommitProfileAvatarRequestDto
  ) => Promise<BackendCommandDto>;
  cancelProfileAvatarEdit: (
    request: CancelProfileAvatarEditRequestDto
  ) => Promise<BackendCommandDto>;
  removeProfileAvatar: () => Promise<BackendCommandDto>;
  errorMessage: string | null;
  isLoading: boolean;
  cancelSyncLinkFlow: () => void;
  refreshStatus: () => Promise<void>;
  revealRecoveryPhrase: () => Promise<RecoveryPhraseFlowResultDto>;
  saveProfileIntent: (
    request: SaveProfileRegistrationIntentRequestDto
  ) => Promise<BackendCommandDto>;
  startSyncLinkFlow: StartSyncLinkFlow;
  syncLinkFlow: SyncLinkFlowState;
}

const AccountStatusContext = createContext<AccountStatusContextValue | null>(null);

const isBackendCommandDto = (response: unknown): response is BackendCommandDto =>
  typeof response === "object" &&
  response !== null &&
  "command" in response &&
  "status" in response &&
  "backend" in response &&
  "unavailableReason" in response;

type ReportedAccountMutationResponse = ProfileAvatarEditResultDto | BackendCommandDto | RecoveryPhraseFlowResultDto;

const assertAppliedCommand = <T,>(response: T): T => {
  if (isBackendCommandDto(response) && response.status === "unavailable") {
    throw new Error(formatAccountUnavailableReason(response.unavailableReason));
  }

  return response;
};

type AccountMutationOptions = {
  refresh?: boolean;
};

const SYNC_LINK_MUTATION_KEY = ["account", "sync-link"] as const;

export const AccountStatusProvider = ({
  children,
  statusQueryEnabled = true,
}: {
  children: ReactNode;
  statusQueryEnabled?: boolean;
}) => {
  const { accountAdapter, appRuntimeAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const syncLinkInFlightRef = useRef(false);
  const shouldDeferRuntimeRefresh = useCallback(
    () => syncLinkInFlightRef.current,
    [],
  );
  const {
    accountStatus,
    errorMessage,
    flushDeferredRuntimeRefresh,
    isLoading,
    refreshStatus,
    setErrorMessage,
  } = useAccountStatusRefresh({
    accountAdapter,
    appRuntimeAdapter,
    enabled: statusQueryEnabled,
    shouldDeferRuntimeRefresh,
  });
  const beginBootstrapMutation = useMutation({
    mutationFn: (request: SaveProfileRegistrationIntentRequestDto) => accountAdapter.beginBootstrap(request),
  });
  const saveProfileIntentMutation = useMutation({
    mutationFn: (request: SaveProfileRegistrationIntentRequestDto) => accountAdapter.saveProfileIntent(request),
  });
  const createUnlockKeyMutation = useMutation({
    mutationFn: () => accountAdapter.createUnlockKey(),
  });
  const revealRecoveryPhraseMutation = useMutation({
    mutationFn: () => accountAdapter.revealRecoveryPhrase(),
    gcTime: 0,
  });
  const beginProfileAvatarEditMutation = useMutation({
    mutationFn: () => accountAdapter.beginProfileAvatarEdit(),
  });
  const beginProfileAvatarRecropMutation = useMutation({
    mutationFn: () => accountAdapter.beginProfileAvatarRecrop(),
  });
  const commitProfileAvatarMutation = useMutation({
    mutationFn: (request: CommitProfileAvatarRequestDto) =>
      accountAdapter.commitProfileAvatar(request),
  });
  const cancelProfileAvatarEditMutation = useMutation({
    mutationFn: (request: CancelProfileAvatarEditRequestDto) =>
      accountAdapter.cancelProfileAvatarEdit(request),
  });
  const removeProfileAvatarMutation = useMutation({
    mutationFn: () => accountAdapter.removeProfileAvatar(),
  });
  const {
    mutateAsync: openSyncLinkMutate,
    reset: resetOpenSyncLinkMutation,
  } = useMutation({
    mutationKey: [...SYNC_LINK_MUTATION_KEY, "open"],
    mutationFn: (request: CreateSyncLinkChallengeRequestDto) => accountAdapter.openSyncLink(request),
    gcTime: 0,
  });
  const {
    mutateAsync: pollSyncLinkOutcomeMutate,
    reset: resetPollSyncLinkOutcomeMutation,
  } = useMutation({
    mutationKey: [...SYNC_LINK_MUTATION_KEY, "poll"],
    mutationFn: (request: PollSyncLinkOutcomeRequestDto) => accountAdapter.pollSyncLinkOutcome(request),
    gcTime: 0,
  });
  const resetSyncLinkMutations = useCallback(() => {
    resetOpenSyncLinkMutation();
    resetPollSyncLinkOutcomeMutation();

    const mutationCache = queryClient.getMutationCache();
    for (const mutation of mutationCache.getAll()) {
      const mutationKey = mutation.options.mutationKey;
      if (
        Array.isArray(mutationKey)
        && mutationKey[0] === SYNC_LINK_MUTATION_KEY[0]
        && mutationKey[1] === SYNC_LINK_MUTATION_KEY[1]
      ) {
        mutationCache.remove(mutation);
      }
    }
  }, [
    queryClient,
    resetOpenSyncLinkMutation,
    resetPollSyncLinkOutcomeMutation,
  ]);

  const runAccountMutation = useCallback(
    async <T,>(
      mutate: () => Promise<T>,
      options?: AccountMutationOptions
    ) => {
      let response: T;
      try {
        response = assertAppliedCommand(await mutate());
      } catch (error) {
        setErrorMessage(
          error instanceof Error ? error.message : "Account action failed."
        );
        throw error;
      }
      setErrorMessage(null);
      if (options?.refresh !== false) {
        await Promise.allSettled([refreshStatus()]);
      }
      return response;
    },
    [refreshStatus]
  );

  const runReportedAccountMutation = useCallback(
    async <T extends ReportedAccountMutationResponse>(
      mutate: () => Promise<T>,
      options?: AccountMutationOptions
    ) => {
      const response = await mutate();
      const command = isBackendCommandDto(response) ? response : response.command;
      if (command.status !== "applied") {
        return response;
      }
      setErrorMessage(null);
      if (options?.refresh !== false) {
        await Promise.allSettled([refreshStatus()]);
      }
      return response;
    },
    [refreshStatus, setErrorMessage]
  );

  const revealRecoveryPhrase = useCallback(
    async () => {
      try {
        return await runReportedAccountMutation(() => revealRecoveryPhraseMutation.mutateAsync());
      } finally {
        revealRecoveryPhraseMutation.reset();
      }
    },
    [revealRecoveryPhraseMutation, runReportedAccountMutation]
  );

  const saveProfileIntent = useCallback(
    (request: SaveProfileRegistrationIntentRequestDto) =>
      runAccountMutation(() => saveProfileIntentMutation.mutateAsync(request)),
    [runAccountMutation, saveProfileIntentMutation]
  );

  const completeOnboardingProfile = useCallback(
    async (
      request: SaveProfileRegistrationIntentRequestDto,
      options?: { refresh?: boolean }
    ) => {
      return runAccountMutation(() => saveProfileIntentMutation.mutateAsync(request), {
        refresh: options?.refresh
      });
    },
    [runAccountMutation, saveProfileIntentMutation]
  );

  const openSyncLink = useCallback(
    async (request: CreateSyncLinkChallengeRequestDto) => {
      try {
        const response = await openSyncLinkMutate(request);
        setErrorMessage(
          response.status === "unavailable"
            ? formatSyncLinkUnavailableReason(response.unavailableReason)
            : null
        );
        return response;
      } catch (error) {
        setErrorMessage(
          error instanceof Error ? error.message : "Couldn't turn on sync."
        );
        throw error;
      } finally {
        resetOpenSyncLinkMutation();
      }
    },
    [openSyncLinkMutate, resetOpenSyncLinkMutation]
  );

  const pollSyncLinkOutcome = useCallback(
    async (request: PollSyncLinkOutcomeRequestDto) => {
      try {
        const response = await pollSyncLinkOutcomeMutate(request);
        setErrorMessage(
          response.status === "unavailable"
            ? formatSyncLinkUnavailableReason(response.unavailableReason)
            : null
        );
        return response;
      } catch (error) {
        setErrorMessage(
          error instanceof Error ? error.message : "Sync link status is unavailable."
        );
        throw error;
      } finally {
        resetPollSyncLinkOutcomeMutation();
      }
    },
    [pollSyncLinkOutcomeMutate, resetPollSyncLinkOutcomeMutation]
  );

  const subscribeSyncLinkChanges = useCallback(
    async (onChange: () => void) => {
      const unsubscribes = await Promise.all([
        appRuntimeAdapter.subscribeUpdated(onChange),
        appRuntimeAdapter.subscribeForegrounded?.(onChange) ?? (() => undefined),
      ]);
      return () => unsubscribes.forEach((unsubscribe) => unsubscribe());
    },
    [appRuntimeAdapter]
  );

  const { cancelSyncLinkFlow, startSyncLinkFlow, syncLinkFlow } =
    useAccountSyncLinkFlow({
      flushDeferredRuntimeRefresh,
      openSyncLink,
      pollSyncLinkOutcome,
      resetSyncLinkMutations,
      setErrorMessage,
      subscribeSyncLinkChanges,
      syncLinkInFlightRef,
    });

  const value = useMemo<AccountStatusContextValue>(
    () => ({
      accountStatus,
      beginBootstrap: (request) =>
        runAccountMutation(
          () => beginBootstrapMutation.mutateAsync(request),
          { refresh: false },
        ),
      completeOnboardingProfile,
      createUnlockKey: () =>
        runAccountMutation(() => createUnlockKeyMutation.mutateAsync()),
      finishFirstRunStep: (step) =>
        runAccountMutation(() => accountAdapter.finishFirstRunStep({ step })),
      beginProfileAvatarEdit: () =>
        runReportedAccountMutation(() => beginProfileAvatarEditMutation.mutateAsync(), {
          refresh: false,
        }),
      beginProfileAvatarRecrop: () =>
        runReportedAccountMutation(() => beginProfileAvatarRecropMutation.mutateAsync(), {
          refresh: false,
        }),
      commitProfileAvatar: (request) =>
        runReportedAccountMutation(() => commitProfileAvatarMutation.mutateAsync(request)),
      cancelProfileAvatarEdit: (request) =>
        runReportedAccountMutation(
          () => cancelProfileAvatarEditMutation.mutateAsync(request),
          { refresh: false }
        ),
      removeProfileAvatar: () =>
        runReportedAccountMutation(() => removeProfileAvatarMutation.mutateAsync()),
      cancelSyncLinkFlow,
      errorMessage,
      isLoading,
      refreshStatus,
      revealRecoveryPhrase,
      saveProfileIntent,
      startSyncLinkFlow,
      syncLinkFlow
    }),
    [
      accountAdapter,
      accountStatus,
      beginBootstrapMutation,
      beginProfileAvatarEditMutation,
      beginProfileAvatarRecropMutation,
      cancelProfileAvatarEditMutation,
      cancelSyncLinkFlow,
      completeOnboardingProfile,
      createUnlockKeyMutation,
      commitProfileAvatarMutation,
      errorMessage,
      isLoading,
      refreshStatus,
      revealRecoveryPhrase,
      removeProfileAvatarMutation,
      saveProfileIntent,
      startSyncLinkFlow,
      syncLinkFlow,
      runAccountMutation,
      runReportedAccountMutation
    ]
  );

  return (
    <AccountStatusContext.Provider value={value}>
      {children}
    </AccountStatusContext.Provider>
  );
};

export const useAccountStatus = (): AccountStatusContextValue => {
  const context = useContext(AccountStatusContext);
  if (!context) {
    throw new Error("AccountStatusProvider is required.");
  }
  return context;
};
