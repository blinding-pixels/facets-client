import type { HomeReadModelNotificationDto } from "@facets/contracts";
import { notificationCopy } from "../../../domains/home-feeds";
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
  const { title, summary, retryActionId } = notificationCopy(notification);

  return {
    id: notification.notificationId,
    title,
    summary,
    timestampText: relativeDateTimeLabel(notification.createdAt, referenceDate) ?? "",
    read: notification.readAt !== null,
    routePath: deriveRoutePath(notification),
    routeActionLabel: retryActionId ? "Try again" : "Open",
    actionKind: retryActionId ? "retry-membership-action" : undefined,
    actionId: retryActionId,
    spaceId: notification.spaceId,
    sourceProjectId: deriveSourceProjectId(notification)
  };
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
