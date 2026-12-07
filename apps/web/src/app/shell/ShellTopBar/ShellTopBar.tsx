import { useRef, useState, type ReactNode } from "react";
import { CaptureBar } from "../CaptureBar";
import { FacetsIcon } from "../../../ui/primitives/FacetsIcon";
import type {
  CaptureEditableDraftDto,
  CapturePreviewResultDto,
  CaptureSubmitResponseDto,
  CaptureSurfaceScopeDto,
} from "@facets/contracts";
import {
  NotificationsButton,
  NotificationsPopover,
  useNotifications,
} from "../notifications";
import type { ShellNotification } from "../notifications";
import {
  QuickThoughtsButton,
  QuickThoughtsPanel,
  type QuickThought,
} from "../quick-thoughts";
import { focusNextFrame } from "../../../ui/deferredFocus";

interface ShellTopBarProps {
  captureResultLabel: string | null;
  contextDescription?: string;
  contextLabel: string;
  onMarkNotificationRead: (notificationId: string) => Promise<void>;
  onNavigateNotification: (routePath: string) => void;
  onRetryMembershipAction: (actionId: string, spaceId: string) => void;
  onDismissQuickThought: (thoughtId: string) => void;
  captureScope: CaptureSurfaceScopeDto;
  captureScopeOptions: CaptureSurfaceScopeDto[];
  onCapturePreview: (
    text: string,
    scope: CaptureSurfaceScopeDto,
  ) => Promise<CapturePreviewResultDto>;
  onCaptureSubmit: (
    sourceText: string,
    draft: CaptureEditableDraftDto,
    scope: CaptureSurfaceScopeDto,
    assigneeMemberIds?: string[],
  ) => Promise<CaptureSubmitResponseDto>;
  onCreateProject?: () => void;
  onQuickThoughtsOpenChange?: (
    open: boolean,
    options?: { restoreFocus?: boolean },
  ) => void;
  onSubmitQuickThought: (text: string) => Promise<CaptureSubmitResponseDto>;
  quickThoughts: QuickThought[];
  quickThoughtsOpen?: boolean;
  notifications?: ShellNotification[];
  notificationsBlocked?: boolean;
  captureReadOnly?: boolean;
  projectActionSpaceName?: string | null;
  sidebarToggle?: ReactNode;
}

const notificationsPanelId = "shell-notifications-panel";
const quickThoughtsPanelId = "shell-quick-thoughts-panel";
const shellActionClassName =
  "inline-flex min-h-[var(--control-height)] items-center justify-center gap-2xs rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const ShellTopBar = ({
  captureReadOnly = false,
  captureResultLabel,
  contextDescription,
  contextLabel,
  onMarkNotificationRead,
  onNavigateNotification,
  onRetryMembershipAction,
  onDismissQuickThought,
  captureScope,
  captureScopeOptions,
  onCapturePreview,
  onCaptureSubmit,
  onCreateProject,
  onQuickThoughtsOpenChange,
  onSubmitQuickThought,
  projectActionSpaceName,
  sidebarToggle,
  quickThoughts,
  quickThoughtsOpen,
  notifications: userNotifications,
  notificationsBlocked = false,
}: ShellTopBarProps) => {
  const [notificationsOpen, setNotificationsOpen] = useState(false);
  const [uncontrolledQuickThoughtsOpen, setUncontrolledQuickThoughtsOpen] =
    useState(false);
  const notificationsTriggerRef = useRef<HTMLButtonElement>(null);
  const resolvedQuickThoughtsOpen =
    quickThoughtsOpen ?? uncontrolledQuickThoughtsOpen;
  const notificationRuntime = useNotifications({
    initialNotifications: userNotifications ?? [],
    isSourceAvailable: true,
    onActivateNotification: (routePath) => {
      setNotificationsOpen(false);
      notificationsTriggerRef.current?.focus();
      onNavigateNotification(routePath);
    },
    onRetryMembershipAction: (actionId, spaceId) => {
      setNotificationsOpen(false);
      notificationsTriggerRef.current?.focus();
      onRetryMembershipAction(actionId, spaceId);
    },
    onMarkNotificationRead,
  });

  const setQuickThoughtsOpen = (
    open: boolean,
    options?: { restoreFocus?: boolean },
  ) => {
    if (onQuickThoughtsOpenChange) {
      onQuickThoughtsOpenChange(open, options);
      return;
    }

    setUncontrolledQuickThoughtsOpen(open);
    if (!open && options?.restoreFocus !== false) {
      focusNextFrame(() =>
        document.querySelector<HTMLElement>("[data-shell-quick-thoughts-trigger='true']"),
      );
    }
  };

  return (
    <header className="section-scored -mx-lg -mt-lg bg-surface px-md py-md">
      <div className="grid min-h-[calc(var(--space-xl)+var(--space-xl))] grid-cols-[minmax(0,1fr)_auto] items-center gap-md xl:grid-cols-[minmax(0,max-content)_minmax(16rem,1fr)_minmax(0,auto)]">
        <div className="col-span-2 row-start-1 flex min-w-0 items-center gap-xs xl:col-span-1 xl:col-start-1">
          {sidebarToggle}
          <h1
            data-route-focus-target="true"
            className="m-0 min-w-0 truncate font-serif text-heading-1 tracking-heading"
            title={contextLabel}
            aria-label={contextDescription ? `${contextLabel}, ${contextDescription}` : undefined}
          >
            {contextLabel}
          </h1>
        </div>
        {!captureReadOnly ? <CaptureBar
          className="col-start-1 row-start-2 min-w-0 w-full xl:col-start-2 xl:row-start-1"
          currentScope={captureScope}
          resultLabel={captureResultLabel}
          scopeOptions={captureScopeOptions}
          onCapturePreview={onCapturePreview}
          onCaptureSubmit={onCaptureSubmit}
        /> : <div className="col-start-1 row-start-2 xl:col-start-2 xl:row-start-1" />}
        <div className="col-start-2 row-start-2 flex flex-wrap items-center justify-end gap-xs xl:col-start-3 xl:row-start-1">
          <div className="relative inline-flex">
            <QuickThoughtsButton
              controlsId={quickThoughtsPanelId}
              expanded={resolvedQuickThoughtsOpen}
              onClick={() => {
                setNotificationsOpen(false);
                setQuickThoughtsOpen(!resolvedQuickThoughtsOpen, {
                  restoreFocus: false,
                });
              }}
            />
            {resolvedQuickThoughtsOpen ? (
              <div className="absolute right-[calc(-1*(var(--space-xl)+var(--space-lg)))] top-[calc(100%+var(--space-xs))] z-20">
                <QuickThoughtsPanel
                  id={quickThoughtsPanelId}
                  thoughts={quickThoughts}
                  onAddThought={onSubmitQuickThought}
                  onClose={() => setQuickThoughtsOpen(false)}
                  onDismissThought={onDismissQuickThought}
                />
              </div>
            ) : null}
          </div>

          {onCreateProject ? (
            <button
              type="button"
              aria-label={`New Project in ${projectActionSpaceName ?? "current Space"}`}
              className={shellActionClassName}
              onClick={onCreateProject}
            >
              <FacetsIcon name="plus" />
              <span>New Project</span>
            </button>
          ) : null}

          <div className="relative inline-flex">
            <NotificationsButton
              ref={notificationsTriggerRef}
              controlsId={notificationsPanelId}
              expanded={notificationsOpen}
              unreadCount={notificationRuntime.unreadCount}
              onClick={() => {
                setQuickThoughtsOpen(false, { restoreFocus: false });
                setNotificationsOpen((current) => !current);
              }}
            />
            {notificationsOpen ? (
              <div className="absolute right-0 top-[calc(100%+var(--space-xs))] z-20">
                <NotificationsPopover
                  id={notificationsPanelId}
                  alertsOff={notificationsBlocked}
                  filter={notificationRuntime.filter}
                  isSourceAvailable={notificationRuntime.isSourceAvailable}
                  notifications={notificationRuntime.visibleNotifications}
                  onActivate={notificationRuntime.activate}
                  onClose={() => {
                    setNotificationsOpen(false);
                    focusNextFrame(() => notificationsTriggerRef.current);
                  }}
                  onFilterChange={notificationRuntime.setFilter}
                  onMarkRead={notificationRuntime.markRead}
                  pendingNotificationIds={
                    notificationRuntime.pendingNotificationIds
                  }
                  statusText={notificationRuntime.statusText}
                />
              </div>
            ) : null}
          </div>
        </div>
      </div>
    </header>
  );
};
