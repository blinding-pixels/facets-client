import type { QuerySpacesReadModelResponseDto, ShellSpaceItem } from "@facets/contracts";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import type {
  ManualVerificationFlowStatusDto,
  SpaceInviteRoleDto,
  SpaceMembershipMutationResultDto,
} from "@facets/contracts";
import { buildSpaceRollupProjection } from "../../../domains/space-rollup";
import { usePlatform } from "../../../platform/context";
import { useWallClock, type WallClockChangeInstants } from "../../../platform/runtime";
import {
  useOperationalDay,
  useSpaceOperationalTodayItems,
  type SharedSurfaceCapturePreview,
  type SharedSurfaceSelectedItem,
} from "../../shared-surfaces";
import { buildProjectHref, SPACE_OVERVIEW_SURFACE_TABS } from "../navigation";
import type {
  SpaceInviteBlockingReason,
  SpaceOverviewRuntimeState,
  SpaceOverviewSurfaceId,
} from "../types";
import { listProjectsForSpace } from "./routeData";
import {
  describeSpaceMutationFailure,
  inviteDeliveryCopy,
  inviteEmailKey,
} from "./authorityCopy";
import { manualVerificationFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import { usePendingInvitesRouteSlice } from "./pendingInvitesRouteSlice";
import {
  manualVerificationExpiryChangeInstants,
  manualVerificationExpiryLabel,
} from "./spaceManualVerificationRuntime";
import { useSpaceBillingRuntime } from "./spaceBillingRuntime";
import { useSpaceOverviewSharedSurfaceRuntime } from "./spaceOverviewSharedSurfaceRuntime";
import { SPACE_OPERATIONAL_UNREAD_COPY } from "./spaceOperationalReadNotice";
import { buildSpaceOperationalTimelineItems } from "./spaceOperationalTimeline";
import type { DeleteSpaceRequestTarget } from "./useDeleteSpaceDialog";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { deriveDeleteSpaceRequestTarget } from "./deleteSpaceRequestTarget";
import { useSpaceDetailQuery } from "./queries";
import { spaceRoutePresentation } from "./spaceRoutePresentation";

interface UseSpaceOverviewRuntimeOptions {
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
  activeOverviewSurface: SpaceOverviewSurfaceId;
  activeFileId?: string | null;
  navigate: (href: string) => void;
  previewCapture?: SharedSurfaceCapturePreview;
  requestDeleteSpace: (
    space: DeleteSpaceRequestTarget,
    invoker?: HTMLElement | null,
  ) => void;
  selectedItem?: SharedSurfaceSelectedItem | null;
  setActiveFileId?: (fileId: string | null) => void;
  setActiveOverviewSurface: (surface: SpaceOverviewSurfaceId) => void;
  spaceId: string;
}

type SpaceOverviewRouteRuntime =
  | {
      status: "loading";
      contextLabel: string;
      shellSpaces: ShellSpaceItem[];
      retry: () => void;
    }
  | {
      status: "unavailable";
      contextLabel: string;
      shellSpaces: ShellSpaceItem[];
      description: string;
      retry: () => void;
    }
  | { status: "ready"; runtime: SpaceOverviewRuntimeState; retry: () => void };

interface ActiveManualVerification {
  memberId: string;
  memberName: string;
  flow: ManualVerificationFlowStatusDto;
  statusMessage: string | null;
}

export const useSpaceOverviewRuntime = ({
  activeOverviewSurface,
  activeFileId = null,
  navigate,
  previewCapture,
  requestDeleteSpace,
  selectedItem = null,
  setActiveFileId,
  setActiveOverviewSurface,
  spaceId,
  spacesSnapshot,
}: UseSpaceOverviewRuntimeOptions): SpaceOverviewRouteRuntime => {
  const { accountAdapter, spacesAdapter, spacesReadModelAdapter } =
    usePlatform();
  const report = useFailureReport();
  const mountedRef = useRef(true);
  const manualVerificationOperationIdRef = useRef(0);
  const routeOperationGenerationRef = useRef(0);
  const [inviteStatusMessage, setInviteStatusMessage] = useState<string | null>(
    null,
  );
  const [followedInvite, setFollowedInvite] = useState<{
    email: string;
    listed: boolean;
  } | null>(null);
  const [inviteBlockingReason, setInviteBlockingReason] = useState<
    SpaceInviteBlockingReason | null
  >(null);
  const [refusedInvite, setRefusedInvite] = useState<{
    email: string;
    role: SpaceInviteRoleDto;
  } | null>(null);
  const [cancellingInviteId, setCancellingInviteId] = useState<string | null>(
    null,
  );
  const [recoveryStatusMessage, setRecoveryStatusMessage] = useState<
    string | null
  >(null);
  const [seatFreed, setSeatFreed] = useState(false);
  const [memberStatusMessage, setMemberStatusMessage] = useState<string | null>(
    null,
  );
  const [startingVerificationMemberId, setStartingVerificationMemberId] =
    useState<string | null>(null);
  const [manualVerification, setManualVerification] =
    useState<ActiveManualVerification | null>(null);
  const [isConfirmingManualVerification, setIsConfirmingManualVerification] =
    useState(false);
  const [isInviting, setIsInviting] = useState(false);
  const [removingMemberId, setRemovingMemberId] = useState<string | null>(null);
  const [roleUpdatingMemberId, setRoleUpdatingMemberId] = useState<
    string | null
  >(null);
  const { loadPendingInvites, pendingInvites } = usePendingInvitesRouteSlice({
    spacesAdapter,
  });
  const detailQuery = useSpaceDetailQuery(
    spaceId,
    spacesReadModelAdapter,
    spacesSnapshot,
  );
  const inviteMemberMutation = useMutation({
    mutationFn: spacesAdapter.inviteMember,
  });
  const removeMemberMutation = useMutation({
    mutationFn: spacesAdapter.removeMember,
  });
  const cancelInviteMutation = useMutation({
    mutationFn: spacesAdapter.cancelInvite,
  });
  const updateMemberRoleMutation = useMutation({
    mutationFn: spacesAdapter.updateMemberRole,
  });
  const refetchDetail = detailQuery.refetch;
  const inviteMemberMutate = inviteMemberMutation.mutateAsync;
  const removeMemberMutate = removeMemberMutation.mutateAsync;
  const cancelInviteMutate = cancelInviteMutation.mutateAsync;
  const updateMemberRoleMutate = updateMemberRoleMutation.mutateAsync;
  const nextManualVerificationOperationId = useCallback(() => {
    manualVerificationOperationIdRef.current += 1;
    return manualVerificationOperationIdRef.current;
  }, []);
  const isManualVerificationOperationCurrent = useCallback(
    (operationId: number) =>
      mountedRef.current &&
      manualVerificationOperationIdRef.current === operationId,
    [],
  );
  const currentRouteOperationGeneration = useCallback(
    () => routeOperationGenerationRef.current,
    [],
  );
  const isRouteOperationCurrent = useCallback(
    (operationGeneration: number) =>
      mountedRef.current &&
      routeOperationGenerationRef.current === operationGeneration,
    [],
  );

  useEffect(() => {
    manualVerificationOperationIdRef.current += 1;
    routeOperationGenerationRef.current += 1;
    setInviteStatusMessage(null);
    setInviteBlockingReason(null);
    setRefusedInvite(null);
    setRecoveryStatusMessage(null);
    setSeatFreed(false);
    setMemberStatusMessage(null);
    setStartingVerificationMemberId(null);
    setManualVerification(null);
    setIsConfirmingManualVerification(false);
    setIsInviting(false);
    setRemovingMemberId(null);
    setRoleUpdatingMemberId(null);
  }, [spaceId]);

  const loadRouteData = useCallback(async () => {
    setMemberStatusMessage(null);
    const results = await Promise.allSettled([
      refetchDetail(),
      loadPendingInvites(),
    ]);
    return results.every(
      (result) =>
        result.status === "fulfilled" &&
        (typeof result.value !== "object" ||
          result.value === null ||
          !("isError" in result.value) ||
          result.value.isError !== true) &&
        result.value !== false,
    );
  }, [loadPendingInvites, refetchDetail]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const snapshot = detailQuery.data ?? null;
  const hasProcessingInvites = pendingInvites.processing.length > 0;
  const hasSnapshot = snapshot !== null;
  useEffect(() => {
    if (hasSnapshot && hasProcessingInvites) {
      void loadPendingInvites();
    }
  }, [hasProcessingInvites, hasSnapshot, loadPendingInvites]);
  const {
    canPublish,
    presentationSpaceName,
    readOnlyReason,
    presentationShellSpaces: shellSpaces,
  } = spaceRoutePresentation(spaceId, spacesSnapshot, snapshot);
  const space = snapshot?.space ?? null;
  const projects = useMemo(
    () => (snapshot ? listProjectsForSpace(snapshot, spaceId) : []),
    [snapshot, spaceId],
  );
  const todayItemsFor = useSpaceOperationalTodayItems(spaceId);
  const spaceMembers = useMemo(() => snapshot?.members ?? [], [snapshot]);
  const spaceOpenInvites = useMemo(() => snapshot?.openInvites ?? [], [snapshot]);

  const {
    projectedSurfaces,
    readNotice: operationalReadNotice,
    readState: operationalReadState,
    sharedSurfaceRuntime,
    today,
  } = useSpaceOverviewSharedSurfaceRuntime({
    calendarShown: activeOverviewSurface === "calendar",
    previewCapture,
    projects,
    selectedItem,
    spaceId,
    spaceName: space?.name ?? "Space",
  });

  const manualVerificationExpiresAt =
    manualVerification?.flow.expiresAtUnixMs ?? null;
  const overviewChangeInstants = useCallback<WallClockChangeInstants>(
    (current) =>
      manualVerificationExpiresAt === null
        ? []
        : manualVerificationExpiryChangeInstants(
            manualVerificationExpiresAt,
            current,
          ),
    [manualVerificationExpiresAt],
  );
  const now = useWallClock(overviewChangeInstants);
  const recordsRead = useOperationalDay({ kind: "records" }, spaceId);
  const records = recordsRead.data?.spaceIds.has(spaceId) ? recordsRead.data.day : null;
  const rollupReadState =
    operationalReadState !== "ready" || records ? operationalReadState : recordsRead.isError ? "failed" : "loading";
  const rollup = useMemo(
    () =>
      buildSpaceRollupProjection({
        projects,
        tasks: projectedSurfaces.tasks,
        events: projectedSurfaces.events,
        records,
        reminders: projectedSurfaces.reminders,
        unreadReason:
          rollupReadState === "ready" ? null : SPACE_OPERATIONAL_UNREAD_COPY[rollupReadState],
      }),
    [projectedSurfaces, projects, records, rollupReadState],
  );
  const timelineItems = useMemo(
    () => buildSpaceOperationalTimelineItems(projectedSurfaces, today),
    [projectedSurfaces, today],
  );

  const invitePolicy = snapshot?.invitePolicy ?? null;
  const billingRuntime = useSpaceBillingRuntime({
    spaceId,
    spacesAdapter,
  });
  const isReadOnly = readOnlyReason !== undefined;
  const requestOverviewDeleteSpace = useCallback(
    (invoker?: HTMLElement | null) => {
      requestDeleteSpace(
        {
          ...deriveDeleteSpaceRequestTarget({
            canDelete: space?.canDelete ?? false,
            space,
            spaceId,
          }),
          membershipStatus: readOnlyReason ?? space?.membershipStatus,
        },
        invoker,
      );
    },
    [
      readOnlyReason,
      requestDeleteSpace,
      space,
      spaceId,
    ],
  );
  const submitInvite = useCallback(
    async (
      email: string,
      role: NonNullable<typeof invitePolicy>["defaultRole"],
    ) => {
      const operationGeneration = currentRouteOperationGeneration();
      setIsInviting(true);
      setInviteStatusMessage(null);
      setFollowedInvite(null);
      setInviteBlockingReason(null);
      try {
        const response = await inviteMemberMutate({
          spaceId,
          email,
          role,
          clientMutationId: createClientMutationId("spaces-invite-member"),
        });
        if (!isRouteOperationCurrent(operationGeneration)) {
          return response.status;
        }
        if (!isMembershipMutationSuccess(response.status)) {
          const failureReason =
            response.denialReason ?? response.unavailableReason;
          if (
            failureReason === "member-limit-exceeded" ||
            failureReason === "subscription-lapsed"
          ) {
            setInviteBlockingReason(failureReason);
            setRefusedInvite({ email, role });
            setRecoveryStatusMessage(null);
            setSeatFreed(false);
          }
          setInviteStatusMessage(
            describeSpaceMutationFailure("invite", failureReason),
          );
          return response.status;
        }
        setFollowedInvite({ email: inviteEmailKey(email), listed: false });
        setInviteBlockingReason(null);
        setRefusedInvite(null);
        return response.status;
      } catch {
        if (!isRouteOperationCurrent(operationGeneration)) {
          return "unavailable";
        }
        setInviteStatusMessage("Facets could not send that invite.");
        return "unavailable";
      } finally {
        if (isRouteOperationCurrent(operationGeneration)) {
          setIsInviting(false);
        }
      }
    },
    [
      currentRouteOperationGeneration,
      inviteMemberMutate,
      invitePolicy,
      isRouteOperationCurrent,
      spaceId,
    ],
  );
  const followedInviteRow = followedInvite
    ? spaceOpenInvites.find(
        (invite) =>
          invite.email !== null &&
          inviteEmailKey(invite.email) === followedInvite.email,
      )
    : undefined;
  useEffect(() => {
    if (followedInviteRow && followedInvite && !followedInvite.listed) {
      setFollowedInvite({ ...followedInvite, listed: true });
    }
  }, [followedInvite, followedInviteRow]);
  const inviteDeliveryMessage = ((): string | null => {
    if (!followedInvite) {
      return null;
    }
    if (followedInviteRow) {
      return inviteDeliveryCopy(followedInviteRow.delivery);
    }
    if (
      spaceMembers.some(
        (member) =>
          member.email !== null &&
          inviteEmailKey(member.email) === followedInvite.email,
      )
    ) {
      return inviteDeliveryCopy("sent");
    }
    return followedInvite.listed ? null : inviteDeliveryCopy("sending");
  })();
  const removeMember = useCallback(
    async (memberId: string) => {
      const member = spaceMembers.find(
        (candidate) => candidate.memberId === memberId,
      );
      const operationGeneration = currentRouteOperationGeneration();
      setRemovingMemberId(memberId);
      setMemberStatusMessage(null);
      try {
        const response = await removeMemberMutate({
          spaceId,
          memberId,
          clientMutationId: createClientMutationId("spaces-remove-member"),
        });
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        if (response.status === "pending") {
          setMemberStatusMessage(
            "Removing member. The list updates once the change is confirmed.",
          );
          return;
        }
        if (!isMembershipMutationSuccess(response.status)) {
          setMemberStatusMessage(
            describeMembershipMutationFailure("remove", response),
          );
          return;
        }
        setMemberStatusMessage(`Removed ${member?.name ?? "member"}.`);
        setSeatFreed(true);
        setRecoveryStatusMessage(`Removed ${member?.name ?? "member"}. A seat is free.`);
      } catch {
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        setMemberStatusMessage("Facets could not remove that member.");
      } finally {
        if (isRouteOperationCurrent(operationGeneration)) {
          setRemovingMemberId((current) =>
            current === memberId ? null : current,
          );
        }
      }
    },
    [
      currentRouteOperationGeneration,
      isRouteOperationCurrent,
      removeMemberMutate,
      spaceId,
      spaceMembers,
    ],
  );
  const cancelOpenInvite = useCallback(
    async (inviteId: string) => {
      const invite = spaceOpenInvites.find(
        (candidate) => candidate.inviteId === inviteId,
      );
      const operationGeneration = currentRouteOperationGeneration();
      setCancellingInviteId(inviteId);
      setRecoveryStatusMessage(null);
      try {
        const response = await cancelInviteMutate({
          spaceId,
          inviteId,
          clientMutationId: createClientMutationId("spaces-cancel-invite"),
        });
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        if (!isMembershipMutationSuccess(response.status)) {
          setRecoveryStatusMessage(
            response.denialReason === "invite-not-open"
              ? "That invite has already ended."
              : "Facets could not cancel that invite.",
          );
          return;
        }
        setSeatFreed(true);
        setRecoveryStatusMessage(
          `Cancelled the invite to ${invite?.email ?? "New Facets Member"}. A seat is free.`,
        );
        void refetchDetail();
      } catch {
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        setRecoveryStatusMessage("Facets could not cancel that invite.");
      } finally {
        if (isRouteOperationCurrent(operationGeneration)) {
          setCancellingInviteId((current) =>
            current === inviteId ? null : current,
          );
        }
      }
    },
    [
      cancelInviteMutate,
      currentRouteOperationGeneration,
      isRouteOperationCurrent,
      refetchDetail,
      spaceId,
      spaceOpenInvites,
    ],
  );
  const updateMemberRole = useCallback(
    async (memberId: string, role: SpaceInviteRoleDto) => {
      const member = spaceMembers.find(
        (candidate) => candidate.memberId === memberId,
      );
      if (member?.role === role) {
        setMemberStatusMessage(
          `${member.name} already has the ${roleLabel(role)} role.`,
        );
        return;
      }
      const operationGeneration = currentRouteOperationGeneration();
      setRoleUpdatingMemberId(memberId);
      setMemberStatusMessage(null);
      try {
        const response = await updateMemberRoleMutate({
          spaceId,
          memberId,
          role,
          clientMutationId: createClientMutationId("spaces-update-member-role"),
        });
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        if (response.status === "pending") {
          setMemberStatusMessage(
            "Changing role. The list updates once the change is confirmed.",
          );
          return;
        }
        if (!isMembershipMutationSuccess(response.status)) {
          setMemberStatusMessage(
            describeMembershipMutationFailure("role", response),
          );
          return;
        }
        setMemberStatusMessage(
          `${member?.name ?? "Member"}'s role changed to ${roleLabel(role)}.`,
        );
      } catch {
        if (!isRouteOperationCurrent(operationGeneration)) {
          return;
        }
        setMemberStatusMessage("Facets could not change that role.");
      } finally {
        if (isRouteOperationCurrent(operationGeneration)) {
          setRoleUpdatingMemberId((current) =>
            current === memberId ? null : current,
          );
        }
      }
    },
    [
      currentRouteOperationGeneration,
      isRouteOperationCurrent,
      spaceId,
      spaceMembers,
      updateMemberRoleMutate,
    ],
  );
  const beginManualVerification = useCallback(
    async (memberId: string): Promise<void> => {
      const member = spaceMembers.find(
        (candidate) => candidate.memberId === memberId,
      );
      const operationId = nextManualVerificationOperationId();
      setStartingVerificationMemberId(memberId);
      setMemberStatusMessage(null);
      setIsConfirmingManualVerification(false);
      try {
        const response = await accountAdapter.beginManualVerificationForMember({
          spaceId,
          memberId,
        });
        if (!isManualVerificationOperationCurrent(operationId)) {
          return;
        }
        if (response.flow?.state === "dismissed") {
          setManualVerification((current) => current?.memberId === memberId ? null : current);
          setMemberStatusMessage("Word check cancelled.");
          return;
        }
        if (
          response.command.status !== "applied" ||
          !response.flow ||
          response.flow.state !== "started" ||
          !response.flow.sessionId
        ) {
          const message = report(manualVerificationFailure(
            response.flow?.unavailableReason ?? response.command.unavailableReason,
          ), { retry: { label: "Start again", run: () => { void beginManualVerification(memberId); } } });
          setMemberStatusMessage(message);
          setManualVerification((current) =>
            current?.memberId === memberId
              ? { ...current, statusMessage: message }
              : current,
          );
          return;
        }
        const memberName = member?.name ?? "Member";
        setManualVerification({
          memberId,
          memberName,
          flow: response.flow,
          statusMessage: `Words compared. Confirm to mark ${memberName} as verified.`,
        });
        setMemberStatusMessage(
          `Words compared for ${memberName}.`,
        );
      } catch {
        if (!isManualVerificationOperationCurrent(operationId)) {
          return;
        }
        setMemberStatusMessage(report(manualVerificationFailure(null), {
          retry: { label: "Try again", run: () => { void beginManualVerification(memberId); } },
        }));
      } finally {
        if (isManualVerificationOperationCurrent(operationId)) {
          setStartingVerificationMemberId(null);
        }
      }
    },
    [
      accountAdapter,
      isManualVerificationOperationCurrent,
      nextManualVerificationOperationId,
      spaceId,
      spaceMembers,
      report,
    ],
  );
  const cancelManualVerification = useCallback(() => {
    nextManualVerificationOperationId();
    setManualVerification(null);
    setMemberStatusMessage(null);
    setStartingVerificationMemberId(null);
    setIsConfirmingManualVerification(false);
  }, [nextManualVerificationOperationId]);
  const confirmManualVerification = useCallback(async () => {
    if (!manualVerification) {
      return;
    }
    const operationId = nextManualVerificationOperationId();
    const sessionId = manualVerification.flow.sessionId;
    if (!sessionId) {
      setManualVerification(null);
      setMemberStatusMessage(report(manualVerificationFailure(null), {
        retry: { label: "Start again", run: () => { void beginManualVerification(manualVerification.memberId); } },
      }));
      return;
    }
    setIsConfirmingManualVerification(true);
    setManualVerification((current) =>
      current?.flow.sessionId === sessionId
        ? { ...current, statusMessage: null }
        : current,
    );
    try {
      const response = await accountAdapter.confirmManualVerification({
        sessionId,
      });
      if (!isManualVerificationOperationCurrent(operationId)) {
        return;
      }
      if (response.command.status !== "applied") {
        const message = report(manualVerificationFailure(response.command.unavailableReason), {
          retry: { label: "Start again", run: () => { void beginManualVerification(manualVerification.memberId); } },
        });
        setManualVerification((current) =>
          current?.flow.sessionId === sessionId
            ? { ...current, statusMessage: message }
            : current,
        );
        setMemberStatusMessage(message);
        return;
      }
      setManualVerification((current) =>
        current?.flow.sessionId === sessionId ? null : current,
      );
      setMemberStatusMessage(
        `Manual verification recorded for ${manualVerification.memberName}.`,
      );
    } catch {
      if (!isManualVerificationOperationCurrent(operationId)) {
        return;
      }
      const message = report(manualVerificationFailure(null), {
        retry: { label: "Start again", run: () => { void beginManualVerification(manualVerification.memberId); } },
      });
      setManualVerification((current) =>
        current?.flow.sessionId === sessionId
          ? { ...current, statusMessage: message }
          : current,
      );
      setMemberStatusMessage(message);
    } finally {
      if (isManualVerificationOperationCurrent(operationId)) {
        setIsConfirmingManualVerification(false);
      }
    }
  }, [
    accountAdapter,
    beginManualVerification,
    report,
    isManualVerificationOperationCurrent,
    manualVerification,
    nextManualVerificationOperationId,
  ]);
  const restartManualVerification = useCallback(async () => {
    if (!manualVerification) {
      return;
    }
    await beginManualVerification(manualVerification.memberId);
  }, [beginManualVerification, manualVerification]);

  const manualVerificationView = manualVerification
    ? {
        memberId: manualVerification.memberId,
        memberName: manualVerification.memberName,
        expiresAtLabel:
          manualVerification.flow.expiresAtUnixMs === null
            ? "Verification in progress"
            : manualVerificationExpiryLabel(
                manualVerification.flow.expiresAtUnixMs,
                now,
              ),
        isConfirming: isConfirmingManualVerification,
        statusMessage: manualVerification.statusMessage,
        onCancel: cancelManualVerification,
        onConfirm: confirmManualVerification,
        onRestart: restartManualVerification,
      }
    : null;

  if (detailQuery.isPending && !snapshot) {
    return {
      status: "loading",
      contextLabel: presentationSpaceName,
      shellSpaces,
      retry: loadRouteData,
    };
  }

  if ((detailQuery.isError && !snapshot) || !snapshot) {
    return {
      status: "unavailable",
      contextLabel: presentationSpaceName,
      shellSpaces,
      description:
        detailQuery.error instanceof Error
          ? detailQuery.error.message
          : "The requested Space is unavailable.",
      retry: loadRouteData,
    };
  }

  return {
    status: "ready",
    retry: loadRouteData,
    runtime: {
      activeOverviewSurface,
      activeFileId,
      billingStatus: {
        canManageBilling: space?.billingStatus.canManageBilling ?? false,
        freezeReason: space?.billingStatus.freezeReason ?? null,
        isOpeningBilling: billingRuntime.isOpeningBilling,
        managementStatusMessage: billingRuntime.managementStatusMessage,
        onOpenBilling: billingRuntime.openPaidBilling,
        state: space?.billingStatus.state ?? "active",
      },
      canDelete: space?.canDelete ?? false,
      lifecycleStatus: {
        admission: space?.lifecycleStatus.admission
          ? {
              state: space.lifecycleStatus.admission.state,
              reason: space.lifecycleStatus.admission.reason,
              updatedAtUnixMs: space.lifecycleStatus.admission.updatedAtUnixMs,
            }
          : null,
      },
      contextLabel: space?.name ?? "Space unavailable",
      canPublish,
      isReadOnly,
      readOnlyReason,
      invite: invitePolicy
        ? {
            availableRoles: invitePolicy.availableRoles,
            blockingReason: inviteBlockingReason,
            canInvite: invitePolicy.canInvite,
            defaultRole: invitePolicy.defaultRole,
            dismissBlockingReason: () => {
              setInviteBlockingReason(null);
              setRefusedInvite(null);
              setRecoveryStatusMessage(null);
              setSeatFreed(false);
            },
            recovery: {
              canManageBilling: space?.billingStatus.canManageBilling ?? false,
              isOpeningBilling: billingRuntime.isOpeningBilling,
              onOpenBilling: billingRuntime.openPaidBilling,
              openInvites: spaceOpenInvites.map((invite) => ({
                id: invite.inviteId,
                email: invite.email,
                role: invite.role,
                delivery: invite.delivery,
                onShowSpaceFull: null,
                isCancelling: cancellingInviteId === invite.inviteId,
              })),
              removableMembers: spaceMembers
                .filter((member) => member.canRemove && member.role !== "owner")
                .map((member) => ({
                  id: member.memberId,
                  name: member.name,
                  isRemoving: removingMemberId === member.memberId,
                })),
              onCancelInvite: cancelOpenInvite,
              onRemoveMember: removeMember,
              refusedInviteEmail: refusedInvite?.email ?? null,
              seatFreed,
              onSendAgain: () =>
                refusedInvite
                  ? submitInvite(refusedInvite.email, refusedInvite.role)
                  : Promise.resolve("unavailable" as const),
              statusMessage: recoveryStatusMessage,
            },
            helperText: invitePolicy.helperText,
            isSubmitting: isInviting,
            statusMessage: inviteStatusMessage ?? inviteDeliveryMessage,
            submit: submitInvite,
            unavailableReason: invitePolicy.unavailableReason,
          }
        : null,
      memberStatusMessage,
      members: spaceMembers.map((member) => ({
        id: member.memberId,
        name: member.name,
        email: member.email,
        pictureDataUrl: member.pictureDataUrl,
        role: member.role,
        canRemove: member.canRemove,
        canVerify: member.canVerify,
        isRemoving: removingMemberId === member.memberId,
        isVerificationStarting:
          startingVerificationMemberId === member.memberId,
        roleChange:
          member.role === "owner" || !member.canRemove
            ? null
            : {
                availableRoles: ROLE_UPDATE_OPTIONS,
                isUpdating: roleUpdatingMemberId === member.memberId,
              },
      })),
      openInvites: spaceOpenInvites.map((invite) => ({
        id: invite.inviteId,
        email: invite.email,
        role: invite.role,
        delivery: invite.delivery,
        onShowSpaceFull:
          invite.delivery === "space-full" || invite.delivery === "billing-blocked"
            ? () => {
                setRefusedInvite(null);
                setInviteBlockingReason(
                  invite.delivery === "space-full" ? "member-limit-exceeded" : "subscription-lapsed"
                );
              }
            : null,
      })),
      navigateToHref: navigate,
      requestDeleteSpace: requestOverviewDeleteSpace,
      overviewTabs: SPACE_OVERVIEW_SURFACE_TABS,
      projects: projects.map((project) => ({
        id: project.sourceProjectId,
        name: project.name,
        href: buildProjectHref(spaceId, project.sourceProjectId),
        today: isReadOnly ? null : todayItemsFor(project.sourceProjectId),
      })),
      filesTarget: {
        scope: "space",
        spaceId,
        sourceProjectId: null,
        heading: `${space?.name ?? "Space"} Files`,
        projectName: "Space Files",
        parentSpaceName: space?.name ?? "Space unavailable",
        ownsSpace: space?.billingStatus.canManageBilling ?? false,
      },
      pendingInvites,
      manualVerification: manualVerificationView,
      rollup,
      setActiveOverviewSurface,
      setActiveFileId,
      shellSpaces,
      spaceId,
      spaceName: space?.name ?? "Space unavailable",
      sharedSurfaceRuntime,
      timelineState: {
        items: timelineItems,
        unread: operationalReadNotice,
      },
      beginManualVerification,
      removeMember,
      updateMemberRole,
      unavailableState:
        space === null
          ? {
              heading: "Space unavailable",
              copy: "This Space could not be opened. Return to Home and try again.",
              returnHref: "/spaces",
            }
          : null,
    },
  };
};

const ROLE_UPDATE_OPTIONS: SpaceInviteRoleDto[] = ["admin", "member", "viewer"];

const describeMembershipMutationFailure = (
  action: "remove" | "role",
  response: SpaceMembershipMutationResultDto,
): string =>
  describeSpaceMutationFailure(
    action,
    response.denialReason ?? response.unavailableReason,
  );

const roleLabel = (role: SpaceInviteRoleDto): string =>
  role.charAt(0).toUpperCase() + role.slice(1);

const isMembershipMutationSuccess = (
  status: SpaceMembershipMutationResultDto["status"],
): boolean =>
  status === "applied" || status === "replayed" || status === "pending";
