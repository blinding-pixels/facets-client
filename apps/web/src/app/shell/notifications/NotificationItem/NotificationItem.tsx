import type { ShellNotification } from "../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface NotificationItemProps {
  isPending?: boolean;
  notification: ShellNotification;
  onActivate?: (notification: ShellNotification) => void;
  onMarkRead?: (notificationId: string) => Promise<void>;
}

export const NotificationItem = ({
  isPending = false,
  notification,
  onActivate,
  onMarkRead
}: NotificationItemProps) => {
  const stateLabel = notification.read ? "Read" : "Unread";

  return (
    <li className={`list-none border-b border-border-muted px-md py-sm${notification.read ? "" : " bg-info-subtle"}`}>
      <article aria-label={`${stateLabel}: ${notification.title}`} className="grid gap-2xs">
        <div className="flex items-start justify-between gap-sm">
          <div className="min-w-0">
            <h3 className="m-0 text-label-sm">{notification.title}</h3>
            {notification.summary ? (
              <p className="mt-2xs mb-0 text-sm text-text-secondary">
                {notification.summary}
              </p>
            ) : null}
          </div>
          {notification.timestampText ? (
            <span className="shrink-0 text-label-xs text-text-secondary">
              {notification.timestampText}
            </span>
          ) : null}
        </div>
        <div className="flex flex-wrap gap-xs">
          {(notification.routePath || notification.actionKind) && onActivate ? (
            <button
              type="button"
              aria-label={`${notification.routeActionLabel ?? "Open"}: ${notification.title}`}
              onClick={() => onActivate(notification)}
              className="rounded-control border border-border-muted bg-surface px-xs py-2xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            >
              {notification.routeActionLabel ?? "Open"}
            </button>
          ) : null}
          {!notification.read && onMarkRead ? (
            <BusyButton
              type="button"
              aria-label={`Mark read: ${notification.title}`}
              aria-busy={isPending}
              busy={isPending}
              onClick={() => {
                void onMarkRead(notification.id);
              }}
              className="rounded-control border border-border-muted bg-surface px-xs py-2xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-not-allowed disabled:opacity-60"
            >
              {isPending ? "Marking read" : "Mark read"}
            </BusyButton>
          ) : null}
        </div>
      </article>
    </li>
  );
};
