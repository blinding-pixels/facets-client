import { useEffect, useRef, useState } from "react";
import type { ProjectHubState } from "../../types";
import { StatePanel } from "../states";
import { BusyButton } from "../../../../ui/BusyButton";
import { focusIfUnmoved } from "../../../../ui/deferredFocus";

interface ProjectUnreadNotificationsProps {
  notifications: ProjectHubState["unreadNotifications"];
  onMarkNotificationRead: (notificationId: string) => Promise<void>;
  onNavigate: (href: string) => void;
}

export const ProjectUnreadNotifications = ({
  notifications,
  onMarkNotificationRead,
  onNavigate
}: ProjectUnreadNotificationsProps) => {
  const [pendingNotificationId, setPendingNotificationId] = useState<string | null>(null);
  const [focusRequest, setFocusRequest] = useState<{
    index: number;
    notificationId: string;
  } | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const isMountedRef = useRef(true);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (
      !focusRequest ||
      notifications.items.some((notification) => notification.id === focusRequest.notificationId)
    ) {
      return undefined;
    }

    const rows = Array.from(listRef.current?.querySelectorAll<HTMLElement>("[data-project-hub-notification-row]") ?? []);
    const targetRow = rows[focusRequest.index] ?? rows[focusRequest.index - 1] ?? null;
    const target = targetRow?.querySelector<HTMLElement>("button:not(:disabled)") ?? headingRef.current;
    const origin = document.activeElement;
    const frame = requestAnimationFrame(() => {
      if (!isMountedRef.current) {
        return;
      }
      focusIfUnmoved(origin, target);
      setFocusRequest(null);
    });

    return () => {
      cancelAnimationFrame(frame);
    };
  }, [focusRequest, notifications.items]);

  if (notifications.unavailableReason) {
    return <StatePanel copy={notifications.unavailableReason} title="Unread unavailable" />;
  }

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby="project-hub-unread-heading"
    >
      <h3 ref={headingRef} id="project-hub-unread-heading" tabIndex={-1} className="m-0 text-heading-4">
        Unread in this Project
      </h3>
      <p className="sr-only" role="status" aria-live="polite">
        {pendingNotificationId
          ? "Marking Project notification read."
          : unreadNotificationStatusText(notifications.items.length)}
      </p>
      {notifications.items.length === 0 ? (
        <p className="mb-0 mt-sm text-text-secondary">
          No unread notifications.
        </p>
      ) : (
        <ul ref={listRef} className="m-0 mt-md grid list-none gap-sm p-0" aria-label="Unread Project notifications">
          {notifications.items.map((notification, index) => {
            const isPending = pendingNotificationId === notification.id;
            return (
              <li
                key={notification.id}
                className="rounded-control border border-border-muted bg-surface-container p-sm"
                data-project-hub-notification-row="true"
              >
                <article aria-label={`Unread: ${notification.title}`} className="grid gap-xs">
                  <div className="flex flex-wrap items-start justify-between gap-sm">
                    <div className="min-w-0">
                      <h4 className="m-0 text-body-sm">{notification.title}</h4>
                      {notification.summary ? (
                        <p className="mb-0 mt-2xs text-sm text-text-secondary">{notification.summary}</p>
                      ) : null}
                    </div>
                    {notification.timestampText ? (
                      <span className="shrink-0 text-label-sm text-text-secondary">{notification.timestampText}</span>
                    ) : null}
                  </div>
                  <div className="flex flex-wrap gap-xs">
                    {notification.routePath ? (
                      <button
                        type="button"
                        className="rounded-control border border-border-muted bg-surface px-xs py-2xs text-label-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                        onClick={() => onNavigate(notification.routePath!)}
                      >
                        Open
                      </button>
                    ) : null}
                    <BusyButton
                      type="button"
                      aria-busy={isPending}
                      busy={isPending}
                      className="rounded-control border border-border-muted bg-surface px-xs py-2xs text-label-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-not-allowed disabled:opacity-60"
                      onClick={() => {
                        setPendingNotificationId(notification.id);
                        setFocusRequest({
                          index,
                          notificationId: notification.id
                        });
                        void onMarkNotificationRead(notification.id)
                          .catch(() => {
                            if (isMountedRef.current) {
                              setFocusRequest(null);
                            }
                          })
                          .finally(() => {
                            if (isMountedRef.current) {
                              setPendingNotificationId(null);
                            }
                          });
                      }}
                    >
                      {isPending ? "Marking read" : "Mark read"}
                    </BusyButton>
                  </div>
                </article>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
};

const unreadNotificationStatusText = (count: number): string =>
  count === 0 ? "No unread Project notifications." : `${count} unread Project notification${count === 1 ? "" : "s"}.`;
