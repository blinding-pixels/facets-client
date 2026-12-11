import { useEffect, useRef } from "react";
import { devicePlatform } from "../../../../platform/shell";
import { NotificationItem } from "../NotificationItem";
import { NotificationsEmptyState } from "../NotificationsEmptyState";
import type { NotificationFilter, ShellNotification } from "../types";

interface NotificationsPopoverProps {
  alertsOff?: boolean;
  filter: NotificationFilter;
  id: string;
  isSourceAvailable?: boolean;
  notifications: ShellNotification[];
  onClose?: () => void;
  onActivate?: (notification: ShellNotification) => void;
  onFilterChange: (filter: NotificationFilter) => void;
  onMarkRead?: (notificationId: string) => Promise<void>;
  pendingNotificationIds?: ReadonlySet<string>;
  statusText?: string;
}

const filters: NotificationFilter[] = ["unread", "all"];
const filterButtonBaseClassName = "rounded-control border border-border-muted px-xs py-2xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const filterButtonClassName = `${filterButtonBaseClassName} bg-surface-low text-text`;
const activeFilterButtonClassName = `${filterButtonBaseClassName} selected-ribbon`;

export const NotificationsPopover = ({
  alertsOff = false,
  filter,
  id,
  isSourceAvailable = true,
  notifications,
  onClose,
  onActivate,
  onFilterChange,
  onMarkRead,
  pendingNotificationIds,
  statusText
}: NotificationsPopoverProps) => {
  const panelRef = useRef<HTMLElement>(null);

  useEffect(() => {
    panelRef.current?.focus();
  }, []);

  useEffect(() => {
    const panel = panelRef.current;
    const focusLost = document.activeElement === null || document.activeElement === document.body;
    if (!panel || !focusLost) {
      return;
    }

    panel.focus();
  }, [filter, notifications]);

  useEffect(() => {
    if (!onClose) {
      return undefined;
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      const panel = panelRef.current;
      if (
        event.key !== "Escape" ||
        !panel ||
        !(event.target instanceof Node) ||
        !panel.contains(event.target)
      ) {
        return;
      }

      event.preventDefault();
      event.stopPropagation();
      onClose();
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [onClose]);

  return (
    <section
      ref={panelRef}
      id={id}
      role="dialog"
      aria-labelledby={`${id}-heading`}
      aria-describedby={`${id}-status`}
      aria-modal="false"
      tabIndex={-1}
      className="w-[min(22.5rem,calc(100vw-2rem))] rounded-panel border border-border-muted bg-surface text-text shadow-soft-subtle"
    >
      <header className="flex items-center justify-between gap-sm border-b border-border-muted px-md py-sm">
        <h2 id={`${id}-heading`} className="sr-only">Notifications</h2>
        <div role="group" aria-label="Notification filter" className="flex gap-xs">
          {filters.map((nextFilter) => (
            <button
              key={nextFilter}
              type="button"
              aria-pressed={filter === nextFilter}
              onClick={() => onFilterChange(nextFilter)}
              className={filter === nextFilter ? activeFilterButtonClassName : filterButtonClassName}
            >
              {nextFilter === "unread" ? "Unread" : "All"}
            </button>
          ))}
        </div>
        {onClose ? (
          <button type="button" className="focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring" aria-label="Close notifications" onClick={onClose}>
            Close
          </button>
        ) : null}
      </header>
      {alertsOff ? (
        <p className="m-0 border-b border-border-muted px-md py-sm text-body-sm text-text">
          Alerts are off. Turn on notifications for Facets in {devicePlatform.systemSettings}.
        </p>
      ) : null}
      <p id={`${id}-status`} role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {isSourceAvailable ? statusText : "Notifications are unavailable."}
      </p>
      <ul aria-label="Notifications list" aria-live="polite" aria-relevant="additions removals" className="m-0 max-h-[26rem] overflow-auto p-0">
        {notifications.length === 0 ? (
          <NotificationsEmptyState filter={filter} isSourceAvailable={isSourceAvailable} />
        ) : (
          notifications.map((notification) => (
            <NotificationItem
              key={notification.id}
              isPending={pendingNotificationIds?.has(notification.id)}
              notification={notification}
              onActivate={onActivate}
              onMarkRead={onMarkRead}
            />
          ))
        )}
      </ul>
    </section>
  );
};
