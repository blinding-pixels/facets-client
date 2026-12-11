import { useMemo, useRef, useState } from "react";
import { useMenuShortcut } from "../../router/useMenuShortcut";
import { devicePlatform } from "../../../platform/shell";
import { FacetsIcon } from "../../../ui/primitives/FacetsIcon";
import { ShellTopBar } from "../ShellTopBar";
import { DeviceRetiredNotice } from "../states/DeviceRetiredNotice";
import { UpdateNotice } from "../states/UpdateNotice";
import { Sidebar } from "../Sidebar";
import type { AppShellProps } from "../types";
import { SidebarContext, type SidebarFocus } from "./sidebar";

export const AppShell = ({
  activeContext,
  activeSpaceId,
  captureResultLabel,
  captureScope,
  captureScopeOptions,
  children,
  contextDescription,
  contextLabel,
  onCaptureSubmit,
  onCapturePreview,
  onCreateProject,
  onCreateSpace,
  onDeleteSpace,
  onOpenSearch,
  onDismissQuickThought,
  onMarkNotificationRead,
  onNavigateNotification,
  onRetryMembershipAction,
  onSelectContext,
  onSelectSpace,
  onSubmitQuickThought,
  profile,
  profileMenuLabel,
  quickThoughts,
  retirementReason,
  onStartOver,
  quickThoughtsOpen,
  onQuickThoughtsOpenChange,
  searchOverlay,
  searchOverlayOpen,
  notifications,
  notificationsBlocked,
  spaces,
  spacesSnapshot
}: AppShellProps) => {
  const activeSpace = spaces.find((space) => space.id === activeSpaceId);
  const activeSpaceName = activeSpace?.name ?? null;
  const closed = activeSpace?.membershipStatus === "closed";
  const visibleNotifications = notifications?.filter((notification) =>
    notification.actionKind !== "retry-membership-action"
    || spaces.find((space) => space.id === notification.spaceId)?.membershipStatus !== "closed"
  );
  const [preferHidden, setPreferHidden] = useState(false);
  const [focus, setFocus] = useState<SidebarFocus | null>(null);
  const hidden = focus ? !focus.shown : preferHidden;
  const sidebarRef = useRef<HTMLDivElement>(null);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const toggleSidebar = () => {
    if (!hidden && sidebarRef.current?.contains(document.activeElement)) toggleRef.current?.focus();
    if (focus) setFocus({ ...focus, shown: hidden });
    else setPreferHidden(!hidden);
  };
  useMenuShortcut("sidebar", toggleSidebar);
  const sidebar = useMemo(() => ({ hidden, setFocus }), [hidden]);

  return (
    <SidebarContext value={sidebar}>
      <div className={`grid h-screen ${hidden ? "grid-cols-[0rem_minmax(0,1fr)]" : "grid-cols-[var(--sidebar-width-expanded)_minmax(0,1fr)]"} overflow-hidden bg-bg text-text font-sans motion-safe:transition-[grid-template-columns] motion-safe:duration-200 motion-safe:ease-out`}>
        <div ref={sidebarRef} className="flex justify-end overflow-hidden" inert={hidden}>
          <Sidebar
            activeContext={activeContext}
            activeSpaceId={activeSpaceId}
            activeSpaceName={activeSpaceName}
            onCreateProject={closed ? undefined : onCreateProject}
            onCreateSpace={onCreateSpace}
            onDeleteSpace={onDeleteSpace}
            onOpenSearch={onOpenSearch}
            onSelectContext={onSelectContext}
            onSelectSpace={onSelectSpace}
            profile={profile}
            profileMenuLabel={profileMenuLabel}
            searchExpanded={searchOverlayOpen}
            spaces={spaces}
            spacesSnapshot={spacesSnapshot}
          />
        </div>
        <main id="main-content" className="flex h-screen min-h-0 flex-col gap-lg overflow-y-auto p-lg">
          <DeviceRetiredNotice reason={retirementReason ?? null} onStartOver={onStartOver} />
          <UpdateNotice />
          <ShellTopBar
            captureResultLabel={captureResultLabel}
            captureScope={captureScope}
            captureScopeOptions={captureScopeOptions}
            captureReadOnly={closed}
            contextDescription={contextDescription}
            contextLabel={contextLabel}
            onMarkNotificationRead={onMarkNotificationRead}
            onNavigateNotification={onNavigateNotification}
            onRetryMembershipAction={onRetryMembershipAction}
            onDismissQuickThought={onDismissQuickThought}
            onCapturePreview={onCapturePreview}
            onCaptureSubmit={onCaptureSubmit}
            onCreateProject={closed ? undefined : onCreateProject}
            onSubmitQuickThought={onSubmitQuickThought}
            notifications={visibleNotifications}
            notificationsBlocked={notificationsBlocked}
            onQuickThoughtsOpenChange={onQuickThoughtsOpenChange}
            projectActionSpaceName={activeSpaceName}
            quickThoughts={quickThoughts}
            quickThoughtsOpen={quickThoughtsOpen}
            sidebarToggle={
              <button
                ref={toggleRef}
                type="button"
                aria-label="Sidebar"
                aria-expanded={!hidden}
                aria-controls="shell-sidebar"
                aria-keyshortcuts={devicePlatform.sidebarAriaShortcut}
                title={`${hidden ? "Show" : "Hide"} sidebar (${devicePlatform.sidebarShortcut})`}
                className="ghost-button interactive-fold inline-flex size-[var(--control-height)] shrink-0 items-center justify-center text-text-secondary"
                onClick={toggleSidebar}
              >
                <FacetsIcon name="sidebar" size="1.25rem" />
              </button>
            }
          />
          {children}
        </main>
        {searchOverlay}
      </div>
    </SidebarContext>
  );
};
