import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type {
  QueryPendingSpaceInvitesResponseDto
} from "@facets/contracts";
import { requestAccountVerificationSurface } from "../../../platform/account";
import { awaitHostQueryReread } from "../../../platform/runtime/hostQueryReread";
import type { SpacesAdapter } from "../../../platform/spaces";
import {
  acceptInviteFailure,
  inviteDiscoveryFailure,
  inviteVerificationFailure,
  isSpaceRefusalReason,
  spaceRefusalFailure,
  unreasonedFailure,
  type FailureMeaning,
} from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import type { PendingInviteInboxViewModel } from "../types";
import {
  buildPendingInviteInboxView,
  emptyPendingInviteResponse,
} from "./pendingInvitesRuntime";
import { reconcilePendingInviteResponse } from "./routeDataReconciliation";
import { spacesQueryKeys } from "./queryKeys";

export interface PendingInvitesRouteSlice {
  loadPendingInvites: () => Promise<boolean>;
  pendingInvites: PendingInviteInboxViewModel;
}

export const usePendingInvitesRouteSlice = ({
  spacesAdapter
}: {
  spacesAdapter: Pick<SpacesAdapter, "acceptInvite" | "queryPendingInvites">;
}): PendingInvitesRouteSlice => {
  const mountedRef = useRef(true);
  const queryClient = useQueryClient();
  const report = useFailureReport();
  const [readStatusMessage, setReadStatusMessage] = useState<string | null>(null);
  const acceptInviteRef = useRef<(inviteId: string) => Promise<"applied" | "unavailable">>(
    async () => "unavailable"
  );
  const [pendingInviteStatusMessage, setPendingInviteStatusMessage] = useState<string | null>(null);
  const [acceptingInviteIds, setAcceptingInviteIds] = useState<Set<string>>(new Set());
  const [acceptedAwaitingRefreshIds, setAcceptedAwaitingRefreshIds] = useState<Set<string>>(new Set());
  const pendingInviteQuery = useQuery({
    queryFn: async () => {
      const response = await spacesAdapter.queryPendingInvites({});
      const current = queryClient.getQueryData<QueryPendingSpaceInvitesResponseDto>(
        spacesQueryKeys.pendingInvites,
      );
      return reconcilePendingInviteResponse(current ?? null, response);
    },
    queryKey: spacesQueryKeys.pendingInvites,
  });
  const acceptInviteMutation = useMutation({
    mutationFn: (inviteId: string) => spacesAdapter.acceptInvite({ inviteId }),
  });
  const pendingInviteRefetch = pendingInviteQuery.refetch;
  const acceptInviteMutate = acceptInviteMutation.mutateAsync;

  const loadPendingInvites = useCallback(async () => {
    setPendingInviteStatusMessage(null);
    const refreshed = await pendingInviteRefetch();
    if (!refreshed.isError) {
      setAcceptedAwaitingRefreshIds((current) =>
        reconcileLocallyAcceptedInviteIds(current, refreshed.data)
      );
    }
    return !refreshed.isError;
  }, [pendingInviteRefetch]);

  const acceptInvite = useCallback(
    async (inviteId: string): Promise<"applied" | "unavailable"> => {
      setAcceptingInviteIds((current) => new Set(current).add(inviteId));
      setPendingInviteStatusMessage(null);
      try {
        const response = await acceptInviteMutate(inviteId);
        if (response.status !== "applied") {
          setPendingInviteStatusMessage(report(
            response.unavailableReason
              ? acceptInviteFailure(response.unavailableReason)
              : unreasonedFailure("Facets couldn't accept this invite. Try again."),
            {
              "verify-email": { label: "Verify email", run: requestAccountVerificationSurface },
              retry: { label: "Try again", run: () => { void acceptInviteRef.current(inviteId); } },
            },
          ));
          return "unavailable";
        }
        setPendingInviteStatusMessage("Invite accepted. Joining this Space.");
        setAcceptedAwaitingRefreshIds((current) => new Set(current).add(inviteId));
        const reread = await awaitHostQueryReread(queryClient, {
          exact: true,
          queryKey: spacesQueryKeys.pendingInvites,
        });
        if (!mountedRef.current) {
          return "unavailable";
        }
        if (!reread) {
          setPendingInviteStatusMessage(
            "Invite accepted. Joining…"
          );
          return "applied";
        }
        setAcceptedAwaitingRefreshIds((current) =>
          reconcileLocallyAcceptedInviteIds(
            current,
            queryClient.getQueryData<QueryPendingSpaceInvitesResponseDto>(spacesQueryKeys.pendingInvites),
          )
        );
        setPendingInviteStatusMessage("Invite accepted. Joining this Space.");
        return "applied";
      } catch {
        setPendingInviteStatusMessage(report(
          unreasonedFailure("Facets couldn't accept this invite. Try again."),
          { retry: { label: "Try again", run: () => { void acceptInviteRef.current(inviteId); } } },
        ));
        return "unavailable";
      } finally {
        setAcceptingInviteIds((current) => {
          const next = new Set(current);
          next.delete(inviteId);
          return next;
        });
      }
    },
    [acceptInviteMutate, queryClient, report]
  );
  useEffect(() => {
    acceptInviteRef.current = acceptInvite;
  }, [acceptInvite]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const readFailure = useMemo(
    () => pendingInviteReadFailure(pendingInviteQuery.data, pendingInviteQuery.error),
    [pendingInviteQuery.data, pendingInviteQuery.error],
  );
  const readFailureWords = readFailure?.words;
  const readFailureFix = readFailure?.fix;
  const readFailureDisposition = readFailure?.disposition;
  useEffect(() => {
    setReadStatusMessage(readFailureWords && readFailureDisposition ? report({
      words: readFailureWords,
      fix: readFailureFix,
      disposition: readFailureDisposition,
    }, {
      "verify-email": { label: "Verify email", run: requestAccountVerificationSurface },
      "link-account": { label: "Open profile menu", run: requestAccountVerificationSurface },
      retry: { label: "Try again", run: () => { void loadPendingInvites(); } },
    }) : null);
  }, [loadPendingInvites, readFailureWords, readFailureFix, readFailureDisposition, report]);

  const pendingInvites = useMemo(
    () =>
      buildPendingInviteInboxView({
        accept: acceptInvite,
        acceptingInviteIds,
        acceptedAwaitingRefreshIds,
        response: pendingInviteQuery.data ?? emptyPendingInviteResponse(),
        statusMessage: pendingInviteStatusMessage ?? readStatusMessage,
        isUnavailable: readFailure !== null,
      }),
    [
      acceptInvite,
      acceptedAwaitingRefreshIds,
      acceptingInviteIds,
      pendingInviteQuery.data,
      readFailure,
      readStatusMessage,
      pendingInviteStatusMessage,
    ]
  );

  return useMemo(
    () => ({
      loadPendingInvites,
      pendingInvites
    }),
    [loadPendingInvites, pendingInvites]
  );
};

const reconcileLocallyAcceptedInviteIds = (
  current: Set<string>,
  response: QueryPendingSpaceInvitesResponseDto | undefined,
): Set<string> => {
  if (!response) return current;
  const stillPendingIds = new Set(response.invites.map((invite) => invite.inviteId));
  const hostProcessingIds = new Set(response.processing.map((invite) => invite.inviteId));
  return new Set(
    [...current].filter((inviteId) => stillPendingIds.has(inviteId) && !hostProcessingIds.has(inviteId))
  );
};

const pendingInviteReadFailure = (
  response: QueryPendingSpaceInvitesResponseDto | undefined,
  error: unknown,
): FailureMeaning | null => {
  if (error) {
    if (typeof error === "object" && "reason" in error && typeof error.reason === "string" && isSpaceRefusalReason(error.reason)) {
      return spaceRefusalFailure(error.reason);
    }
    return unreasonedFailure("Facets couldn't load your invites. Try again.");
  }
  if (response?.verificationUnavailableReason) {
    return inviteVerificationFailure(response.verificationUnavailableReason);
  }
  const discovery = response?.discovery;
  const failedPackage = discovery?.packages.find((item) => item.state === "materialization-failed");
  if (failedPackage || discovery?.status === "unavailable") {
    const reason = failedPackage?.reason ?? discovery?.unavailableReason;
    return reason ? inviteDiscoveryFailure(reason) : unreasonedFailure("Facets couldn't check for invites. Try again.");
  }
  return null;
};
