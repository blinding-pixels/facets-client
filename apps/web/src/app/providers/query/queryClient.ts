import { QueryClient, type QueryKey, type Updater } from "@tanstack/react-query";
import {
  accountQueryKeys,
  isLockedBootstrapQueryKey,
} from "../../../features/account-status";
import {
  isRuntimeQueryKey,
  runtimeQueryKeys,
  type RuntimeStatus,
} from "../../../platform/runtime";
import { appRuntimeQueryKeys } from "../appRuntimeQueryKeys";

export const createFacetsQueryClient = (): QueryClient =>
  new QueryClient({
    defaultOptions: {
      queries: {
        networkMode: "always",
        retry: false,
        refetchOnReconnect: false,
        refetchOnWindowFocus: false,
        staleTime: 0
      },
      mutations: {
        networkMode: "always",
        retry: false
      }
    }
  });

export const setQueryDataForAuthorityGeneration = <TData>(
  queryClient: QueryClient,
  authorityGeneration: number | null,
  queryKey: QueryKey,
  updater: Updater<TData | undefined, TData | undefined>,
): boolean => {
  const current = queryClient.getQueryData<RuntimeStatus>(runtimeQueryKeys.backend);
  if (current && (authorityGeneration === null || authorityGeneration < current.authorityGeneration)) {
    return false;
  }
  queryClient.setQueryData<TData>(queryKey, updater);
  return true;
};

export const clearAuthorityBoundQueryState = (queryClient: QueryClient): void => {
  for (const query of queryClient.getQueryCache().findAll({
    predicate: (query) => isAuthenticatedReadModelQueryKey(query.queryKey),
  })) {
    query.reset();
  }
  queryClient.removeQueries({
    predicate: (query) =>
      !isRuntimeQueryKey(query.queryKey) &&
      !isLockedBootstrapQueryKey(query.queryKey) &&
      !isAuthenticatedReadModelQueryKey(query.queryKey),
  });
  queryClient.getMutationCache().clear();
};

const isAuthenticatedReadModelQueryKey = (
  queryKey: readonly unknown[],
): boolean =>
  isAccountReadModelQueryKey(queryKey) || isAppRuntimeQueryKey(queryKey);

const isAccountReadModelQueryKey = (
  queryKey: readonly unknown[],
): boolean => queryKey[0] === accountQueryKeys.all[0];

const isAppRuntimeQueryKey = (
  queryKey: readonly unknown[],
): boolean => queryKey[0] === appRuntimeQueryKeys.all[0];
