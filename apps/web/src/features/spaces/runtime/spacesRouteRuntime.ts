import type { AppRuntimeUnavailableReasonDto, QuerySpacesReadModelResponseDto, ShellSpaceItem } from "@facets/contracts";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { useMutation } from "@tanstack/react-query";
import { usePlatform } from "../../../platform/context";
import { useOperationalTodayItems } from "../../shared-surfaces";
import { buildSpaceOverviewHref } from "../navigation";
import type { SpaceProjectMutationViewResult, SpacesRuntimeState } from "../types";
import { useOwnMemberReturnsRouteSlice } from "./ownMemberReturnsRouteSlice";
import { usePendingInvitesRouteSlice } from "./pendingInvitesRouteSlice";
import { reconcileSpacesRouteSpaceViews } from "./routeDataReconciliation";
import { shellSpaceFromReadModel, shellSpacesFromSnapshot } from "../../../platform/read-models";
import { spaceProjectMutationFailureMessage } from "./spaceMutationRuntime";
import { spaceBillingFieldsFromReadModel } from "./spaceBillingFields";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { publicFailureMessageFromUnknown } from "../../../platform/ipc/publicFailure";

type SpacesRouteRuntime =
  | { status: "loading"; contextLabel: string; shellSpaces: ShellSpaceItem[]; retry: () => void }
  | { status: "ready"; runtime: SpacesRuntimeState; retry: () => void };

const SPACES_LIST_UNAVAILABLE_DESCRIPTION =
  "Spaces are unavailable. You can retry or create a Space.";

const SPACES_LIST_UNAVAILABLE_DESCRIPTION_BY_REASON: Record<AppRuntimeUnavailableReasonDto, string> = {
  "account-mismatch": "Facets couldn't open your Spaces. Try again.",
  "device-mismatch": "Facets couldn't open your Spaces. Try again.",
  "grant-missing": "Facets couldn't open your Spaces. Try again.",
  "grant-revoked": "Facets couldn't open your Spaces. Try again.",
  locked: "Unlock Facets to see your Spaces.",
  "portable-recovery-required": "Use your recovery phrase to see your Spaces.",
  "provider-unavailable": `Facets couldn't read your Spaces. ${SPACES_LIST_UNAVAILABLE_DESCRIPTION}`,
  "workspace-unavailable": `No workspace is available to read Spaces from. ${SPACES_LIST_UNAVAILABLE_DESCRIPTION}`
};

const spacesListUnavailableDescription = (error: unknown, reason: AppRuntimeUnavailableReasonDto | null): string => {
  if (reason) {
    return SPACES_LIST_UNAVAILABLE_DESCRIPTION_BY_REASON[reason];
  }
  const failureMessage = publicFailureMessageFromUnknown(error);
  return failureMessage
    ? `${failureMessage} ${SPACES_LIST_UNAVAILABLE_DESCRIPTION}`
    : SPACES_LIST_UNAVAILABLE_DESCRIPTION;
};

interface UseSpacesRouteRuntimeOptions {
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
  spacesLoading: boolean;
  spacesError: unknown;
  spacesUnavailableReason: AppRuntimeUnavailableReasonDto | null;
  navigate: (href: string) => void;
  requestDeleteSpace: (space: SpacesRuntimeState["spaces"][number], invoker?: HTMLElement | null) => void;
  reportStatus: (message: string) => void;
  refreshShell: () => Promise<void>;
}

export const useCreateSpace = () => {
  const { spacesAdapter } = usePlatform();
  const { mutateAsync } = useMutation({
    mutationFn: (request: { name: string; clientMutationId: string }) => spacesAdapter.createSpace(request),
  });
  return useCallback(
    async (
      name: string,
      clientMutationId = createClientMutationId("spaces-create-space")
    ): Promise<SpaceProjectMutationViewResult & { spaceId?: string }> => {
      try {
        const response = await mutateAsync({ name, clientMutationId });
        if (response.status === "denied" || response.status === "unavailable") {
          return { status: response.status, message: spaceProjectMutationFailureMessage("Space creation", response) };
        }
        if (!response.spaceId) {
          return { status: "unavailable", message: "The Space was created but couldn't be opened. Find it in the sidebar." };
        }
        return { status: response.status, message: `Created Space ${name}.`, spaceId: response.spaceId };
      } catch (error) {
        return { status: "unavailable", message: error instanceof Error ? error.message : "Space creation is unavailable." };
      }
    },
    [mutateAsync]
  );
};

export const useSpacesRouteRuntime = ({
  spacesSnapshot,
  spacesLoading,
  spacesError,
  spacesUnavailableReason,
  navigate,
  requestDeleteSpace,
  refreshShell,
  reportStatus
}: UseSpacesRouteRuntimeOptions): SpacesRouteRuntime => {
  const { spacesAdapter: spacesMutationAdapter } = usePlatform();
  const mountedRef = useRef(true);
  const spacesViewRef = useRef<SpacesRuntimeState["spaces"]>([]);
  const { loadPendingInvites, pendingInvites } = usePendingInvitesRouteSlice({
    spacesAdapter: spacesMutationAdapter
  });
  const { loadOwnMemberReturns, ownMemberReturns } = useOwnMemberReturnsRouteSlice({
    spacesAdapter: spacesMutationAdapter
  });
  const createSpaceOnly = useCreateSpace();
  const data = useMemo(() => spacesSnapshot ? { snapshot: spacesSnapshot, shellSpaces: shellSpacesFromSnapshot(spacesSnapshot) } : null, [spacesSnapshot]);
  const hasProcessingInvites = pendingInvites.processing.length > 0;

  const hasSnapshot = spacesSnapshot !== null;

  useEffect(() => {
    if (hasSnapshot && hasProcessingInvites) {
      void loadPendingInvites();
    }
  }, [hasProcessingInvites, hasSnapshot, loadPendingInvites]);

  const loadRouteData = useCallback(() => {
    void Promise.allSettled([refreshShell(), loadPendingInvites(), loadOwnMemberReturns()]);
  }, [loadOwnMemberReturns, loadPendingInvites, refreshShell]);

  const createSpace = useCallback(
    async (name: string): Promise<SpaceProjectMutationViewResult> => {
      const created = await createSpaceOnly(name);
      if (!created.spaceId) {
        if (mountedRef.current) {
          reportStatus(created.message);
        }
        return created;
      }
      const [shellResult] = await Promise.allSettled([refreshShell()]);
      const message = shellResult.status === "fulfilled"
        ? created.message
        : `${created.message} It may take a moment to show up.`;
      if (!mountedRef.current) {
        return { status: created.status, message };
      }
      reportStatus(message);
      navigate(buildSpaceOverviewHref(created.spaceId));
      return { status: created.status, message };
    },
    [createSpaceOnly, navigate, refreshShell, reportStatus]
  );

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const todayItemsFor = useOperationalTodayItems();
  const rawSpaces = useMemo(
    () =>
      (data?.snapshot.spaces ?? []).map((space) => ({
        ...shellSpaceFromReadModel(space),
        canDelete: space.canDelete,
        href: buildSpaceOverviewHref(space.spaceId),
        today: todayItemsFor(space.spaceId),
        ...spaceBillingFieldsFromReadModel(space)
      })),
    [data?.snapshot.spaces, todayItemsFor]
  );
  const spaces = useMemo(
    () => reconcileSpacesRouteSpaceViews(spacesViewRef.current, rawSpaces),
    [rawSpaces]
  );

  useEffect(() => {
    spacesViewRef.current = spaces;
  }, [spaces]);

  const runtime = useMemo<SpacesRuntimeState>(() => {
    return {
      createSpace,
      listUnavailableDescription:
        !spacesLoading && !data ? spacesListUnavailableDescription(spacesError, spacesUnavailableReason) : undefined,
      navigateToHref: navigate,
      requestDeleteSpace,
      pendingInvites,
      ownMemberReturns,
      shellSpaces: data?.shellSpaces ?? [],
      spaces
    };
  }, [
    createSpace,
    data,
    navigate,
    ownMemberReturns,
    pendingInvites,
    requestDeleteSpace,
    spaces,
    spacesError,
    spacesUnavailableReason,
    spacesLoading
  ]);

  if (spacesLoading && !data) {
    return {
      status: "loading",
      contextLabel: "Spaces",
      shellSpaces: [],
      retry: loadRouteData
    };
  }

  return {
    status: "ready",
    runtime,
    retry: loadRouteData
  };
};
