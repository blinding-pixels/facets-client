import type { HomeReadModelNotificationDto } from "@facets/contracts";

export interface NotificationCopy {
  title: string;
  summary: string;
  retryActionId?: string;
}

export const notificationCopy = (notification: HomeReadModelNotificationDto): NotificationCopy =>
  localSpaceNoticeCopy(notification)
  ?? membershipRetryCopy(notification)
  ?? inviteNotificationCopy(notification)
  ?? { title: deriveNotificationTitle(notification), summary: deriveNotificationSummary(notification) };

const localSpaceNoticeCopy = (notification: HomeReadModelNotificationDto): NotificationCopy | null => {
  if (
    (notification.reason !== "sync-conflicting-carrier"
      && notification.reason !== "file-deleted-before-attach"
      && notification.reason !== "membership-removal-stuck"
      && notification.reason !== "space-invite-not-sent"
      && notification.reason !== "teammate-activity")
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

const membershipRetryCopy = (notification: HomeReadModelNotificationDto): NotificationCopy | null => {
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
    retryActionId: notification.entityId,
  };
};

const inviteNotificationCopy = (notification: HomeReadModelNotificationDto): NotificationCopy | null => {
  const displaySpaceName = safeText(notification.summary.displaySpaceName) ?? "this Space";
  const memberName = safeText(notification.summary.memberName) ?? "New member";

  switch (notification.reason) {
    case "space-invite-received":
      return {
        title: "New Space invite",
        summary: `${safeText(notification.summary.memberName) ?? "Someone"} invited you to ${safeText(notification.summary.displaySpaceName) ?? "a Space"}.`
      };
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
