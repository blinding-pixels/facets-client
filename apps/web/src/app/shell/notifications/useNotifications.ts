import { useEffect, useMemo, useState } from "react";
import type { NotificationFilter, NotificationsViewModel, ShellNotification } from "./types";

interface UseNotificationsOptions {
  initialNotifications?: ShellNotification[];
  isSourceAvailable?: boolean;
  onActivateNotification?: (routePath: string) => void;
  onRetryMembershipAction?: (actionId: string, spaceId: string) => void;
  onMarkNotificationRead?: (notificationId: string) => Promise<void>;
  onStatusChange?: (message: string) => void;
}

const EMPTY_NOTIFICATIONS: ShellNotification[] = [];

const areNotificationsEqual = (left: ShellNotification[], right: ShellNotification[]): boolean => {
  if (left.length !== right.length) {
    return false;
  }

  return left.every((notification, index) => {
    const candidate = right[index];

    return candidate !== undefined
      && candidate.id === notification.id
      && candidate.title === notification.title
      && candidate.summary === notification.summary
      && candidate.timestampText === notification.timestampText
      && candidate.read === notification.read
      && candidate.routePath === notification.routePath
      && candidate.routeActionLabel === notification.routeActionLabel
      && candidate.actionKind === notification.actionKind
      && candidate.actionId === notification.actionId;
  });
};

export const useNotifications = (options: UseNotificationsOptions = {}): NotificationsViewModel => {
  const sourceNotifications = options.initialNotifications ?? EMPTY_NOTIFICATIONS;
  const [notifications, setNotifications] = useState<ShellNotification[]>(sourceNotifications);
  const [filter, setFilter] = useState<NotificationFilter>("unread");
  const [pendingNotificationIds, setPendingNotificationIds] = useState<ReadonlySet<string>>(new Set());

  useEffect(() => {
    if (options.isSourceAvailable !== true) {
      return;
    }

    setNotifications((current) => (
      areNotificationsEqual(current, sourceNotifications) ? current : sourceNotifications
    ));
  }, [options.isSourceAvailable, sourceNotifications]);

  const unreadCount = notifications.filter((notification) => !notification.read).length;
  const visibleNotifications = useMemo(
    () => notifications.filter((notification) => filter === "all" || !notification.read),
    [filter, notifications]
  );
  const statusText = unreadCount > 0
    ? `${unreadCount} unread notification${unreadCount === 1 ? "" : "s"}`
    : "No unread notifications";

  const markRead = async (notificationId: string): Promise<void> => {
    if (!options.onMarkNotificationRead || pendingNotificationIds.has(notificationId)) {
      return;
    }

    setPendingNotificationIds((current) => new Set(current).add(notificationId));
    try {
      await options.onMarkNotificationRead(notificationId);
    } catch {
      options.onStatusChange?.("Notification could not be updated.");
    } finally {
      setPendingNotificationIds((current) => {
        const next = new Set(current);
        next.delete(notificationId);
        return next;
      });
    }
  };

  const activate = (notification: ShellNotification): void => {
    if (
      notification.actionKind === "retry-membership-action"
      && notification.actionId
      && notification.spaceId
      && options.onRetryMembershipAction
    ) {
      options.onRetryMembershipAction(notification.actionId, notification.spaceId);
      return;
    }
    if (!notification.routePath || !options.onActivateNotification) {
      return;
    }

    if (!notification.read) {
      void markRead(notification.id);
    }
    options.onActivateNotification(notification.routePath);
  };

  return {
    notifications,
    visibleNotifications,
    unreadCount,
    filter,
    statusText,
    isSourceAvailable: options.isSourceAvailable ?? false,
    pendingNotificationIds,
    setFilter,
    markRead,
    activate
  };
};
