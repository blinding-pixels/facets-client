import { useCallback, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import type { SpacesAdapter } from "../../../platform/spaces";
import type { OwnMemberReturnNoticesViewModel } from "../types";
import { buildOwnMemberReturnNoticesView } from "./ownMemberReturnsRuntime";
import { spacesQueryKeys } from "./queryKeys";

export interface OwnMemberReturnsRouteSlice {
  loadOwnMemberReturns: () => Promise<boolean>;
  ownMemberReturns: OwnMemberReturnNoticesViewModel;
}

export const useOwnMemberReturnsRouteSlice = ({
  spacesAdapter
}: {
  spacesAdapter: Pick<SpacesAdapter, "queryOwnMemberReturns">;
}): OwnMemberReturnsRouteSlice => {
  const ownMemberReturnsQuery = useQuery({
    queryFn: () => spacesAdapter.queryOwnMemberReturns({}),
    queryKey: spacesQueryKeys.ownMemberReturns,
  });
  const ownMemberReturnsRefetch = ownMemberReturnsQuery.refetch;

  const loadOwnMemberReturns = useCallback(async () => {
    const refreshed = await ownMemberReturnsRefetch();
    return !refreshed.isError;
  }, [ownMemberReturnsRefetch]);

  const ownMemberReturns = useMemo(
    () => buildOwnMemberReturnNoticesView(ownMemberReturnsQuery.data ?? null),
    [ownMemberReturnsQuery.data]
  );

  return useMemo(
    () => ({
      loadOwnMemberReturns,
      ownMemberReturns
    }),
    [loadOwnMemberReturns, ownMemberReturns]
  );
};
