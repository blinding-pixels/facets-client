import { formatDisplayDate } from "../../../domains/date-time";
import type {
  QueryPendingSpaceInvitesResponseDto,
  RecipientClaimedInviteProcessingDto,
  RecipientPendingSpaceInviteDto,
} from "@facets/contracts";
import type {
  PendingInviteInboxViewModel,
  PendingInviteRowViewModel,
  ProcessingInviteRowViewModel,
} from "../types";

export const buildPendingInviteInboxView = ({
  accept,
  acceptedAwaitingRefreshIds,
  acceptingInviteIds,
  response,
  statusMessage,
  isUnavailable,
}: {
  accept: PendingInviteInboxViewModel["accept"];
  acceptedAwaitingRefreshIds: Set<string>;
  acceptingInviteIds: Set<string>;
  response: QueryPendingSpaceInvitesResponseDto | null;
  statusMessage: string | null;
  isUnavailable: boolean;
}): PendingInviteInboxViewModel => ({
  accept,
  discoveryMessage: describeDeliveredInviteDiscovery(response),
  items: (response?.invites ?? [])
    .filter(
      (invite) =>
        invite.inviteState === "pending" &&
        !acceptedAwaitingRefreshIds.has(invite.inviteId),
    )
    .map((invite) =>
      pendingInviteRowView(invite, acceptingInviteIds.has(invite.inviteId)),
    ),
  processing: [
    ...(response?.processing ?? []).map(processingInviteRowView),
    ...(response?.invites ?? [])
      .filter(
        (invite) =>
          invite.inviteState === "pending" &&
          acceptedAwaitingRefreshIds.has(invite.inviteId) &&
          !(response?.processing ?? []).some(
            (item) => item.inviteId === invite.inviteId,
          ),
      )
      .map((invite) => ({
        id: invite.inviteId,
        displaySpaceName: invite.displaySpaceName,
        role: invite.role,
        inviteState: invite.inviteState,
        processingState: "waiting-for-authority" as const,
        statusLabel: invite.inviterDisplayName
          ? `Waiting for ${invite.inviterDisplayName} to share this Space's content.`
          : "Waiting for your inviter to share this Space's content.",
      })),
  ],
  statusMessage,
  isUnavailable,
});

export const emptyPendingInviteResponse =
  (): QueryPendingSpaceInvitesResponseDto => ({
    invites: [],
    processing: [],
    discovery: null,
    verificationUnavailableReason: null,
  });

const pendingInviteRowView = (
  invite: RecipientPendingSpaceInviteDto,
  isAccepting: boolean,
): PendingInviteRowViewModel => ({
  id: invite.inviteId,
  displaySpaceName: invite.displaySpaceName,
  rejoining: invite.rejoining,
  role: invite.role,
  inviterDisplayName: invite.inviterDisplayName,
  expiresAtLabel: formatInviteExpiry(invite.expiresAtUnixMs),
  isAccepting,
});

const processingInviteRowView = (
  invite: RecipientClaimedInviteProcessingDto,
): ProcessingInviteRowViewModel => ({
  id: invite.inviteId,
  displaySpaceName: invite.displaySpaceName,
  role: invite.role,
  processingState: invite.processingState,
  inviteState: invite.inviteState,
  statusLabel: processingStatusLabel(invite),
});

const describeDeliveredInviteDiscovery = (
  response: QueryPendingSpaceInvitesResponseDto | null,
): string | null => {
  if (!response) {
    return "Checking for Space invites.";
  }

  const discovery = response.discovery ?? null;
  if (!discovery) {
    return "Checking for Space invites.";
  }

  const relayPackageCount = discovery.relayPackageCount ?? null;
  if (relayPackageCount === 0) {
    return null;
  }

  const hasUnrenderedNewlyMaterializedPackages =
    discovery.packages.length === 0 ||
    discovery.packages.some((item) => item.state === "materialized");

  if (
    relayPackageCount !== null &&
    relayPackageCount > 0 &&
    hasUnrenderedNewlyMaterializedPackages &&
    response.invites.length === 0 &&
    response.processing.length === 0
  ) {
    return "New invites found.";
  }

  return null;
};

const formatInviteExpiry = (expiresAtUnixMs: number): string => {
  if (!Number.isFinite(expiresAtUnixMs)) {
    return "Invite expiry unavailable";
  }

  const date = new Date(expiresAtUnixMs);
  if (Number.isNaN(date.getTime())) {
    return "Invite expiry unavailable";
  }

  return `Expires ${formatDisplayDate(date, {
    month: "short",
    day: "numeric",
    year: "numeric",
  })}`;
};

const processingStatusLabel = (
  invite: RecipientClaimedInviteProcessingDto,
): string => {
  if (invite.inviteState === "superseded") {
    return "Replaced by a newer invite";
  }
  if (invite.processingState === "cancelled") {
    return invite.inviterDisplayName
      ? `${invite.inviterDisplayName} cancelled this invite.`
      : "Your inviter cancelled this invite.";
  }
  if (invite.inviteState === "denied") {
    return "Invitation denied";
  }
  switch (invite.processingState) {
    case "processed":
      return "Ready to open";
    case "expired":
      return "Invite expired before joining completed";
    case "space-closed":
      return "This Space was closed.";
    case "sent-to-old-device":
      return `This invite was sent to your old device. Ask ${invite.inviterDisplayName ?? "your inviter"} to invite you again.`;
    case "unavailable":
      return "Processing unavailable";
    case "waiting-for-authority":
    default:
      return invite.inviterDisplayName
        ? `Waiting for ${invite.inviterDisplayName} to share this Space's content.`
        : "Waiting for your inviter to share this Space's content.";
  }
};
