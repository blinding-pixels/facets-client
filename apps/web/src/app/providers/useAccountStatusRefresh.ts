import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import { useQuery } from "@tanstack/react-query";
import type { AccountBootstrapStatusDto } from "@facets/contracts";
import type { PlatformContextValue } from "../../platform/context";
import { accountQueryKeys } from "../../features/account-status";

type UseAccountStatusRefreshParams = Pick<
  PlatformContextValue,
  "accountAdapter" | "appRuntimeAdapter"
> & {
  enabled?: boolean;
  shouldDeferRuntimeRefresh?: () => boolean;
};

interface AccountStatusRefreshState {
  accountStatus: AccountBootstrapStatusDto | null;
  errorMessage: string | null;
  flushDeferredRuntimeRefresh: () => Promise<void>;
  isLoading: boolean;
  refreshStatus: () => Promise<void>;
  setErrorMessage: Dispatch<SetStateAction<string | null>>;
}

export const useAccountStatusRefresh = ({
  accountAdapter,
  appRuntimeAdapter,
  enabled = true,
  shouldDeferRuntimeRefresh,
}: UseAccountStatusRefreshParams): AccountStatusRefreshState => {
  const [actionErrorMessage, setErrorMessage] = useState<string | null>(null);
  const deferredRuntimeRefreshRef = useRef(false);
  const accountQuery = useQuery<AccountBootstrapStatusDto>({
    queryKey: accountQueryKeys.status,
    queryFn: () => accountAdapter.queryStatus(),
    enabled,
    gcTime: 0,
    staleTime: 0,
  });
  const refetchAccountStatus = accountQuery.refetch;

  const refreshStatus = useCallback(async () => {
    if (!enabled) {
      return;
    }
    const result = await refetchAccountStatus();
    setErrorMessage(
      result.error instanceof Error
        ? result.error.message
        : result.isError
          ? "Account status is unavailable."
          : null,
    );
  }, [enabled, refetchAccountStatus]);

  const refreshFromRuntimeSignal = useCallback(() => {
    if (shouldDeferRuntimeRefresh?.()) {
      deferredRuntimeRefreshRef.current = true;
      return;
    }
    void refreshStatus();
  }, [refreshStatus, shouldDeferRuntimeRefresh]);

  const flushDeferredRuntimeRefresh = useCallback(async () => {
    if (!deferredRuntimeRefreshRef.current) {
      return;
    }
    deferredRuntimeRefreshRef.current = false;
    await refreshStatus();
  }, [refreshStatus]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => {};

    void appRuntimeAdapter
      .subscribeForegrounded?.(() => {
        if (!disposed) {
          refreshFromRuntimeSignal();
        }
      })
      .then((nextUnsubscribe) => {
        if (!nextUnsubscribe) {
          return;
        }
        if (disposed) {
          nextUnsubscribe();
          return;
        }

        unsubscribe = nextUnsubscribe;
      })
      .catch(() => {
      });

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [appRuntimeAdapter, refreshFromRuntimeSignal]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => {};

    void appRuntimeAdapter
      .subscribeUpdated(() => {
        if (!disposed) {
          refreshFromRuntimeSignal();
        }
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }

        unsubscribe = nextUnsubscribe;
      })
      .catch(() => {
      });

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [appRuntimeAdapter, refreshFromRuntimeSignal]);

  return {
    accountStatus: accountQuery.data ?? null,
    errorMessage:
      actionErrorMessage ??
      (accountQuery.error instanceof Error
        ? accountQuery.error.message
        : accountQuery.isError
          ? "Account status is unavailable."
          : null),
    flushDeferredRuntimeRefresh,
    isLoading: accountQuery.isPending && !accountQuery.data,
    refreshStatus,
    setErrorMessage,
  };
};
