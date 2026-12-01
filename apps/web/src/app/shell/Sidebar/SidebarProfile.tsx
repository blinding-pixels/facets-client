import { useEffect, useRef, useState } from "react";
import type { QuerySpacesReadModelResponseDto, ShellSpaceItem } from "@facets/contracts";
import type { ShellProfile } from "../types";
import { useAccountStatus } from "../../providers/AccountStatusProvider";
import { useRuntimeStatus } from "../../providers/RuntimeStatusProvider";
import {
  AccountStatusPanel,
  ProfileAvatarEditor,
} from "../../../features/account-status";
import { AccountSettingsDialog } from "../../../features/account-settings";
import { ProfileAvatarVisual } from "../../../ui/ProfileAvatarVisual";
import { ACCOUNT_VERIFICATION_EVENT } from "../../../platform/account";
import { usePlatform } from "../../../platform/context";
import { useProfileMenu } from "./useProfileMenu";
import { BusyButton } from "../../../ui/BusyButton";
import { focusNextFrame } from "../../../ui/deferredFocus";

interface SidebarProfileProps {
  menuLabel: string;
  onDeleteSpace?: (space: ShellSpaceItem, invoker?: HTMLElement | null) => void;
  profile: ShellProfile;
  spaces?: ShellSpaceItem[];
  spacesSnapshot?: QuerySpacesReadModelResponseDto | null;
}

export const SidebarProfile = ({
  menuLabel,
  onDeleteSpace,
  profile,
  spaces = [],
  spacesSnapshot,
}: SidebarProfileProps) => {
  const { accountAdapter, backupAdapter } = usePlatform();
  const {
    accountStatus,
    beginProfileAvatarEdit,
    beginProfileAvatarRecrop,
    cancelProfileAvatarEdit,
    commitProfileAvatar,
    isLoading: isAccountStatusLoading,
    removeProfileAvatar,
    cancelSyncLinkFlow,
    startSyncLinkFlow,
    syncLinkFlow,
  } = useAccountStatus();
  const { lock, relayStatus, runtimeStatus } = useRuntimeStatus();
  const accountStatusHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const {
    closeMenu,
    isLockPending,
    isOpen: menuOpen,
    lockButtonRef,
    menuHeadingRef,
    openMenu,
    runLock,
    statusMessage,
    toggleMenu,
    triggerRef,
  } = useProfileMenu({ lock });

  const [settingsOpen, setSettingsOpen] = useState(false);
  const openSettings = () => {
    closeMenu({ restoreFocus: false });
    setSettingsOpen(true);
  };
  const closeSettings = () => {
    setSettingsOpen(false);
    focusNextFrame(() => triggerRef.current);
  };

  useEffect(() => {
    const openSettingsShortcut = (event: KeyboardEvent) => {
      if (event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey && event.key === ",") {
        event.preventDefault();
        closeMenu({ restoreFocus: false });
        setSettingsOpen(true);
      }
    };
    window.addEventListener("keydown", openSettingsShortcut);
    return () => window.removeEventListener("keydown", openSettingsShortcut);
  }, [closeMenu]);

  const profileLabel = `${profile.name} profile`;

  useEffect(() => {
    const openAccountStatus = () => {
      openMenu({ focusMenu: false });
      focusNextFrame(() => accountStatusHeadingRef.current);
    };

    window.addEventListener(ACCOUNT_VERIFICATION_EVENT, openAccountStatus);
    return () => window.removeEventListener(ACCOUNT_VERIFICATION_EVENT, openAccountStatus);
  }, [openMenu]);

  return (
    <div className="relative" aria-label={profileLabel}>
      <div className="flex items-center gap-sm rounded-control border border-border-muted bg-surface p-sm text-text shadow-[inset_0_1px_0_var(--color-border-score)]">
        <ProfileAvatarVisual
          dataUrl={accountStatus?.avatar.previewDataUrl ?? null}
          displayName={profile.name}
          initials={profile.initials}
          sizeClassName="h-[calc(var(--space-xl)+var(--space-sm))] w-[calc(var(--space-xl)+var(--space-sm))] text-body-sm"
        />
        <span className="grid min-w-0 flex-1 gap-2xs">
          <strong>{profile.name}</strong>
          <button
            ref={triggerRef}
            type="button"
            aria-expanded={menuOpen}
            aria-haspopup="dialog"
            aria-controls="sidebar-profile-menu"
            className="text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            onClick={toggleMenu}
          >
            {menuLabel}
          </button>
        </span>
      </div>
      {menuOpen ? (
        <section
          id="sidebar-profile-menu"
          aria-label="Profile menu"
          aria-labelledby="sidebar-profile-menu-heading"
          className="fixed bottom-[calc(var(--space-xl)+var(--space-xl)+var(--space-sm))] left-[var(--space-sm)] z-20 grid max-h-[calc(100vh-var(--space-xl)-var(--space-xl)-var(--space-xl)-var(--space-sm))] w-[22rem] max-w-[calc(100vw-var(--space-md))] gap-sm overflow-y-auto scroll-pb-36 rounded-panel border border-border-muted bg-surface p-sm shadow-soft-subtle"
          role="dialog"
        >
          <h2
            id="sidebar-profile-menu-heading"
            ref={menuHeadingRef}
            tabIndex={-1}
            className="sr-only"
          >
            Profile menu
          </h2>
          <div className="grid gap-sm rounded-control bg-surface-low p-sm shadow-[inset_0_1px_0_var(--color-border-score)]">
            <div className="cluster items-center gap-sm">
              <ProfileAvatarVisual
                dataUrl={accountStatus?.avatar.previewDataUrl ?? null}
                displayName={profile.name}
                initials={profile.initials}
                sizeClassName="h-[3rem] w-[3rem] text-title-sm"
              />
              <div className="grid min-w-0 gap-2xs">
                <p className="m-0 truncate text-title-sm text-text">
                  {profile.name}
                </p>
              </div>
            </div>
          </div>
          {accountStatus ? (
            <ProfileAvatarEditor
              avatar={accountStatus.avatar}
              displayName={profile.name}
              initials={profile.initials}
              onBeginEdit={beginProfileAvatarEdit}
              onBeginRecrop={beginProfileAvatarRecrop}
              onCancelEdit={cancelProfileAvatarEdit}
              onCommit={commitProfileAvatar}
              onRemove={removeProfileAvatar}
            />
          ) : null}
          <AccountStatusPanel
            accountAdapter={accountAdapter}
            backupAdapter={backupAdapter}
            isLoading={isAccountStatusLoading}
            onCancelSyncLinkFlow={cancelSyncLinkFlow}
            onStartSyncLinkFlow={startSyncLinkFlow}
            relayStatus={relayStatus}
            syncLinkFlow={syncLinkFlow}
            syncStatus={runtimeStatus?.sync ?? null}
            status={accountStatus}
            spacesSnapshot={spacesSnapshot ?? null}
            headingRef={accountStatusHeadingRef}
          />
          <div className="sticky bottom-0 z-10 grid gap-xs border-t border-border-muted bg-surface pt-xs">
            <button
              type="button"
              className="flex items-center justify-between rounded-control border border-border-muted bg-surface-low px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              aria-keyshortcuts="Meta+Comma"
              onClick={openSettings}
            >
              <span>Settings</span>
              <kbd className="font-sans text-label-sm text-text-secondary">⌘,</kbd>
            </button>
            <BusyButton
              ref={lockButtonRef}
              type="button"
              className="rounded-control border border-danger-subtle bg-danger-subtle px-sm py-xs text-left font-medium text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:opacity-60"
              busy={isLockPending}
              onClick={() => void runLock()}
            >
              {isLockPending ? "Locking Facets…" : "Lock Facets"}
            </BusyButton>
            <button
              type="button"
              className="rounded-control border border-border-muted bg-surface-low px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              onClick={() => closeMenu()}
            >
              Close menu
            </button>
          </div>
        </section>
      ) : null}
      {settingsOpen ? (
        <AccountSettingsDialog onClose={closeSettings} spaceActions={{ spaces, onDeleteSpace }} />
      ) : null}
      <p
        className={`m-0 text-label-sm text-text-secondary ${statusMessage ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {statusMessage ?? ""}
      </p>
    </div>
  );
};
