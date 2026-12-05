import { ShellTopBar } from "../ShellTopBar";
import { DeviceRetiredNotice } from "../states/DeviceRetiredNotice";
import { Sidebar } from "../Sidebar";
import type { AppShellProps } from "../types";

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

  return (
    <div className="grid h-screen grid-cols-[var(--sidebar-width-expanded)_minmax(0,1fr)] overflow-hidden bg-bg text-text font-sans">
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
      <main id="main-content" className="flex h-screen min-h-0 flex-col gap-lg overflow-y-auto p-lg">
        <DeviceRetiredNotice reason={retirementReason ?? null} onStartOver={onStartOver} />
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
        />
        {children}
      </main>
      {searchOverlay}
    </div>
  );
};
