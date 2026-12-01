import type { NotificationFilter } from "../types";

interface NotificationsEmptyStateProps {
  filter: NotificationFilter;
  isSourceAvailable?: boolean;
}

export const NotificationsEmptyState = ({
  filter,
  isSourceAvailable = true
}: NotificationsEmptyStateProps) => (
  <li role="status" aria-live="polite" className="list-none p-xl text-center text-text-secondary">
    {!isSourceAvailable
      ? "Notifications are unavailable."
      : filter === "unread" ? "You're all caught up." : "No notifications yet."}
  </li>
);
