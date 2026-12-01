export type NotificationFilter = "unread" | "all";

export interface ShellNotification {
  id: string;
  title: string;
  summary?: string;
  timestampText?: string;
  read: boolean;
  routePath?: string;
  routeActionLabel?: string;
  actionKind?: "retry-membership-action";
  actionId?: string;
  spaceId?: string | null;
  sourceProjectId?: string | null;
}

export interface NotificationsViewModel {
  notifications: ShellNotification[];
  visibleNotifications: ShellNotification[];
  unreadCount: number;
  filter: NotificationFilter;
  statusText: string;
  isSourceAvailable: boolean;
  pendingNotificationIds: ReadonlySet<string>;
  setFilter: (filter: NotificationFilter) => void;
  markRead: (notificationId: string) => Promise<void>;
  activate: (notification: ShellNotification) => void;
}
