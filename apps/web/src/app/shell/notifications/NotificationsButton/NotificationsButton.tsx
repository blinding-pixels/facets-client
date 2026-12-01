import { forwardRef } from "react";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";

interface NotificationsButtonProps {
  controlsId?: string;
  expanded?: boolean;
  unreadCount?: number;
  onClick?: () => void;
}

export const NotificationsButton = forwardRef<HTMLButtonElement, NotificationsButtonProps>(({
  controlsId,
  expanded = false,
  unreadCount = 0,
  onClick
}, ref) => {
  const normalizedCount = Number.isFinite(unreadCount) ? Math.max(0, Math.floor(unreadCount)) : 0;
  const label = normalizedCount > 0
    ? `Notifications, ${normalizedCount} unread notification${normalizedCount === 1 ? "" : "s"}`
    : "Notifications, no unread notifications";
  const badgeLabel = normalizedCount > 99 ? "99+" : String(normalizedCount);

  return (
    <span className="relative inline-flex">
      <button
        ref={ref}
        type="button"
        aria-controls={controlsId}
        aria-expanded={expanded}
        aria-haspopup="dialog"
        aria-label={label}
        className="h-[var(--control-height)] w-[var(--control-height)] rounded-control border border-border-muted bg-surface text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        title="Notifications"
        onClick={onClick}
      >
        <FacetsIcon name={normalizedCount > 0 ? "bell-ringing" : "bell"} />
      </button>
      {normalizedCount > 0 ? (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute -right-[0.45rem] -top-[0.35rem] inline-flex min-h-[1.25rem] min-w-[1.25rem] items-center justify-center rounded-full border-2 border-surface bg-danger px-[0.25rem] text-[0.6875rem] font-bold text-on-primary"
        >
          {badgeLabel}
        </span>
      ) : null}
    </span>
  );
});

NotificationsButton.displayName = "NotificationsButton";
