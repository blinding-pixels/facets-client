import type { AppRuntimeSurfaceDto } from "@facets/contracts";
import type { Query, QueryClient, QueryKey } from "@tanstack/react-query";
import { accountSettingsQueryKeys } from "../../features/account-settings";
import { accountQueryKeys } from "../../features/account-status";
import { documentsQueryKeys } from "../../features/documents";
import { filesQueryKeys } from "../../features/files";
import { searchQueryKeys } from "../../features/search";
import { operationalDayQueryKeys, sharedSurfaceQueryKeys } from "../../features/shared-surfaces";
import { spacesQueryKeys } from "../../features/spaces";
import { syncActivityQueryKey } from "../../platform/runtime";
import { queueHostQueryReread } from "../../platform/runtime/hostQueryReread";

const hostReadModelQueryKeys = [
  spacesQueryKeys.all,
  sharedSurfaceQueryKeys.all,
  documentsQueryKeys.all,
  filesQueryKeys.all,
  searchQueryKeys.all,
  syncActivityQueryKey,
] as const satisfies readonly QueryKey[];

const queryKeysBySurface: Record<
  AppRuntimeSurfaceDto,
  readonly QueryKey[]
> = {
  documents: [documentsQueryKeys.all, searchQueryKeys.all],
  home: [sharedSurfaceQueryKeys.all, searchQueryKeys.all],
  profile: [],
  runtime: [],
  spaces: [
    ...hostReadModelQueryKeys,
    accountSettingsQueryKeys.all,
    accountQueryKeys.devices,
    accountQueryKeys.storage,
    operationalDayQueryKeys.all,
  ],
  workspace: hostReadModelQueryKeys,
  files: [filesQueryKeys.all, syncActivityQueryKey, accountQueryKeys.storage],
  "account-settings": [
    accountSettingsQueryKeys.all,
    accountQueryKeys.devices,
    accountQueryKeys.storage,
    accountQueryKeys.backup,
    operationalDayQueryKeys.all,
  ],
};

export const allHostReadModelQueryKeys = hostReadModelQueryKeys;

export const invalidateHostReadModelQueries = async (
  queryClient: QueryClient,
  queryKeys: readonly QueryKey[],
): Promise<void> => {
  const queries = new Set(
    queryKeys.flatMap((queryKey) => queryClient.getQueryCache().findAll({ queryKey })),
  );
  await Promise.all([...queries].map((query) => rereadAfterHostChange(queryClient, query)));
};

export const supersedeHostReadModelQueries = async (
  queryClient: QueryClient,
  queryKeys: readonly QueryKey[],
): Promise<void> => {
  for (const queryKey of queryKeys) queryClient.removeQueries({ queryKey, type: "inactive" });
  const cancelled = queryKeys.map((queryKey) => queryClient.cancelQueries({ queryKey }));
  await Promise.all([
    ...cancelled,
    ...queryKeys.map((queryKey) => queryClient.invalidateQueries({ queryKey })),
  ]);
};

const rereadAfterHostChange = (queryClient: QueryClient, query: Query): Promise<void> => {
  if (!query.isActive()) {
    queryClient.getQueryCache().remove(query);
    return Promise.resolve();
  }
  const filters = { queryKey: query.queryKey, exact: true };
  if (query.state.fetchStatus === "idle") {
    return queryClient.invalidateQueries(filters, { cancelRefetch: false });
  }
  return queueHostQueryReread(query, () =>
    queryClient.getQueryCache().get(query.queryHash) === query
      ? rereadAfterHostChange(queryClient, query)
      : undefined,
  );
};

export const hostReadModelQueryKeysForSurfaces = (
  surfaces: readonly AppRuntimeSurfaceDto[],
): readonly QueryKey[] => {
  const queryKeys = new Map<string, QueryKey>();

  for (const surface of surfaces) {
    for (const queryKey of queryKeysBySurface[surface]) {
      queryKeys.set(JSON.stringify(queryKey), queryKey);
    }
  }

  return [...queryKeys.values()];
};
