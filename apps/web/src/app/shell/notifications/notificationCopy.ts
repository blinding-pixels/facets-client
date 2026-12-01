import type { HomeReadModelNotificationDto } from "@facets/contracts";
import { relativeDateTimeLabel } from "../../../domains/home-read-model";
import { matchAppRoute } from "../../router/routes";
import type { ShellNotification } from "./types";

type RouteBearingNotification = {
  routePath?: unknown;
};

export const shellNotificationFromHomeNotification = (
  notification: HomeReadModelNotificationDto,
  referenceDate: Date
): ShellNotification => {
  const inviteCopy = inviteNotificationCopy(notification);
  const membershipRetry = membershipRetryNotification(notification);
  const localSpaceNotice = localSpaceNoticeCopy(notification);

  return {
    id: notification.notificationId,
    title:
      localSpaceNotice?.title
      ?? membershipRetry?.title
      ?? inviteCopy?.title
      ?? deriveNotificationTitle(notification),
    summary:
      localSpaceNotice?.summary
      ?? membershipRetry?.summary
      ?? inviteCopy?.summary
      ?? deriveNotificationSummary(notification),
    timestampText: relativeDateTimeLabel(notification.createdAt, referenceDate) ?? "",
    read: notification.readAt !== null,
    routePath: deriveRoutePath(notification),
    routeActionLabel: membershipRetry ? "Try again" : "Open",
    actionKind: membershipRetry ? "retry-membership-action" : undefined,
    actionId: membershipRetry?.actionId,
    spaceId: notification.spaceId,
    sourceProjectId: deriveSourceProjectId(notification)
  };
};

const localSpaceNoticeCopy = (
  notification: HomeReadModelNotificationDto
): { title: string; summary: string } | null => {
  if (
    (notification.reason !== "sync-conflicting-carrier"
      && notification.reason !== "file-deleted-before-attach"
      && notification.reason !== "membership-removal-stuck"
      && notification.reason !== "space-invite-not-sent")
  ) {
    return null;
  }
  const title = safeText(notification.summary.title);
  const body = safeText(notification.summary.body);
  if (!title || !body) {
    return null;
  }
  return { title, summary: body };
};

const membershipRetryNotification = (
  notification: HomeReadModelNotificationDto
): { title: string; summary: string; actionId: string } | null => {
  if (
    notification.reason !== "membership-action-not-applied"
    || notification.entityKind !== "membership-retry"
    || typeof notification.entityId !== "string"
    || notification.entityId.trim().length === 0
    || typeof notification.spaceId !== "string"
    || notification.spaceId.trim().length === 0
  ) {
    return null;
  }
  return {
    title: "Membership change was not applied",
    summary: "Your membership change was not applied. Review the current members, then try again.",
    actionId: notification.entityId,
  };
};

const inviteNotificationCopy = (
  notification: HomeReadModelNotificationDto
): { title: string; summary: string } | null => {
  const displaySpaceName = safeText(notification.summary.displaySpaceName) ?? "this Space";
  const memberName = safeText(notification.summary.memberName) ?? "New member";

  switch (notification.reason) {
    case "space-invite-accepted":
      return {
        title: "Invite accepted",
        summary: `${displaySpaceName} will open once your invite is confirmed.`
      };
    case "space-invite-processed":
      return {
        title: "New member added",
        summary: `${memberName} can now access ${displaySpaceName}.`
      };
    case "space-invite-expired":
      return {
        title: "Space invite expired",
        summary: `Ask the Space owner to send a new invite for ${displaySpaceName}.`
      };
    case "space-invite-revoked":
      return {
        title: "Space invite revoked",
        summary: `The invite for ${displaySpaceName} is no longer available.`
      };
    case "space-invite-denied":
      return {
        title: "Space invite unavailable",
        summary: "Open the invite inbox for the latest status."
      };
    default:
      return null;
  }
};

const safeText = (value: unknown): string | undefined => {
  if (typeof value !== "string") {
    return undefined;
  }
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : undefined;
};

const deriveRoutePath = (notification: HomeReadModelNotificationDto): string | undefined => {
  const directRoutePath = safeRoutePath((notification as RouteBearingNotification).routePath);
  if (directRoutePath) {
    return directRoutePath;
  }

  return safeRoutePath(notification.summary.routePath);
};

const deriveSourceProjectId = (notification: HomeReadModelNotificationDto): string | null =>
  notification.target?.sourceProjectId ?? null;

const safeRoutePath = (value: unknown): string | undefined => {
  if (typeof value !== "string") {
    return undefined;
  }
  const trimmed = value.trim();
  if (!trimmed.startsWith("/") || trimmed.startsWith("//")) {
    return undefined;
  }

  let routeUrl: URL;
  try {
    routeUrl = new URL(trimmed, "https://facets.local");
  } catch {
    return undefined;
  }

  const route = matchAppRoute(routeUrl.pathname);

  return route.kind === "not-found" ? undefined : `${routeUrl.pathname}${routeUrl.search}${routeUrl.hash}`;
};

const deriveNotificationTitle = (notification: HomeReadModelNotificationDto): string => {
  const title = safeText(notification.summary.title);
  if (title) {
    return title;
  }

  return notification.reason
    .split(/[-_]/g)
    .map((part) => (part ? `${part[0]!.toUpperCase()}${part.slice(1)}` : part))
    .join(" ");
};

const deriveNotificationSummary = (notification: HomeReadModelNotificationDto): string =>
  notification.entityKind ? `${notification.entityKind} update` : "Facets update";
