import type {
  QueryPendingSpaceInvitesResponseDto,
  QuerySpacesReadModelResponseDto
} from "@facets/contracts";
import { reconcileArrayByKey, reconcileNullableRecord } from "../../../platform/runtime/readModelReconciliation";
import type { SpacesRouteSpaceViewModel } from "../types";

export const reconcileSpacesReadModelSnapshot = (
  current: QuerySpacesReadModelResponseDto | null | undefined,
  next: QuerySpacesReadModelResponseDto | null
): QuerySpacesReadModelResponseDto | null => {
  if (!next) {
    return null;
  }
  if (!current) {
    return next;
  }

  const spaces = reconcileArrayByKey(current.spaces, next.spaces, (space) => space.spaceId);
  const projects = reconcileArrayByKey(
    current.projects,
    next.projects,
    (project) => `${project.spaceId}:${project.sourceProjectId}`
  );
  const invitePolicies = reconcileArrayByKey(
    current.invitePolicies,
    next.invitePolicies,
    (policy) => policy.spaceId
  );

  if (
    spaces === current.spaces &&
    projects === current.projects &&
    invitePolicies === current.invitePolicies
  ) {
    return current;
  }

  return {
    spaces,
    projects,
    invitePolicies
  };
};

export const reconcileSpacesRouteSpaceViews = (
  current: SpacesRouteSpaceViewModel[],
  next: SpacesRouteSpaceViewModel[]
): SpacesRouteSpaceViewModel[] => reconcileArrayByKey(current, next, (space) => space.id);

export const reconcilePendingInviteResponse = (
  current: QueryPendingSpaceInvitesResponseDto | null,
  next: QueryPendingSpaceInvitesResponseDto
): QueryPendingSpaceInvitesResponseDto => {
  if (!current) {
    return next;
  }

  const nextProcessingIds = new Set(next.processing.map((invite) => invite.inviteId));
  const nextPendingIds = new Set(next.invites.map((invite) => invite.inviteId));
  const locallyProcessing = current.processing.filter(
    (invite) => shouldKeepLocallyProcessingInvite(invite.inviteId, nextProcessingIds, nextPendingIds)
  );
  const locallyProcessingIds = new Set(locallyProcessing.map((invite) => invite.inviteId));
  const invites = reconcileArrayByKey(
    current.invites,
    next.invites.filter((invite) => !locallyProcessingIds.has(invite.inviteId)),
    (invite) => invite.inviteId
  );
  const processing = reconcileArrayByKey(
    current.processing,
    [...next.processing, ...locallyProcessing],
    (invite) => invite.inviteId
  );
  const discovery = reconcileNullableRecord(
    current.discovery ?? null,
    next.discovery ?? null
  );

  if (
    invites === current.invites &&
    processing === current.processing &&
    current.verificationUnavailableReason === next.verificationUnavailableReason &&
    discovery === (current.discovery ?? null)
  ) {
    return current;
  }

  return {
    invites,
    processing,
    verificationUnavailableReason: next.verificationUnavailableReason ?? null,
    discovery
  };
};

const shouldKeepLocallyProcessingInvite = (
  inviteId: string,
  nextProcessingIds: ReadonlySet<string>,
  nextPendingIds: ReadonlySet<string>
): boolean => !nextProcessingIds.has(inviteId) && nextPendingIds.has(inviteId);
