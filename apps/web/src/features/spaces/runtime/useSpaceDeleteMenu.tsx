import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";

interface SpaceDeleteEligibility {
  membershipStatus?: string;
  cloudCleanupStatus?: "in-progress" | "done" | "needs-attention";
  canDelete?: boolean;
}

export const isSpaceForgetTarget = (space: SpaceDeleteEligibility): boolean =>
  space.membershipStatus === "removed" || space.membershipStatus === "device-revoked" || space.membershipStatus === "closed";

export const isSpaceCleanupInProgress = (space: SpaceDeleteEligibility): boolean =>
  space.membershipStatus === "closed" && space.cloudCleanupStatus === "in-progress";

export const canDeleteOrForgetSpace = (space: SpaceDeleteEligibility): boolean =>
  !isSpaceCleanupInProgress(space) && (isSpaceForgetTarget(space) || Boolean(space.canDelete));

interface SpaceDeleteMenuOptions<T extends { id: string } & SpaceDeleteEligibility> {
  spaces: T[];
  canDelete: (space: T) => boolean;
  onDelete?: (space: T, invoker?: HTMLElement | null) => void;
  fallbackFocusRef: RefObject<HTMLElement | null>;
}

export const useSpaceDeleteMenu = <T extends { id: string } & SpaceDeleteEligibility>({
  spaces, canDelete, onDelete, fallbackFocusRef
}: SpaceDeleteMenuOptions<T>) => {
  const [menu, setMenu] = useState<{ spaceId: string; invoker: HTMLElement | null } | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const menuItemRef = useRef<HTMLButtonElement | null>(null);
  const currentSpace = menu ? spaces.find((space) => space.id === menu.spaceId) : undefined;
  const eligible = (space: T): boolean => Boolean(onDelete && !isSpaceCleanupInProgress(space) && (isSpaceForgetTarget(space) || canDelete(space)));
  const menuAvailable = Boolean(currentSpace && eligible(currentSpace));

  const closeMenu = (restoreFocus = true): void => {
    setMenu(null);
    if (restoreFocus) menu?.invoker?.focus();
  };

  useEffect(() => {
    if (menu && !menuAvailable) {
      setMenu(null);
      fallbackFocusRef.current?.focus();
    }
  }, [fallbackFocusRef, menu, menuAvailable]);

  useEffect(() => {
    menuItemRef.current?.focus();
  }, [menu]);

  const requestDelete = (spaceId: string, invoker: HTMLElement | null): void => {
    const space = spaces.find((candidate) => candidate.id === spaceId);
    if (space && eligible(space)) onDelete?.(space, invoker);
  };

  const openDeleteMenu = (space: T, invoker: HTMLElement | null): void => {
    if (eligible(space)) setMenu({ spaceId: space.id, invoker });
  };

  const handleSpaceButtonKeyDown = (event: KeyboardEvent<HTMLButtonElement>, space: T): void => {
    if (eventTargetAcceptsTextInput(event.target) || !eligible(space)) return;
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      requestDelete(space.id, event.currentTarget);
    } else if (event.shiftKey && event.key === "F10") {
      event.preventDefault();
      openDeleteMenu(space, event.currentTarget);
    }
  };

  const isMenuOpen = (spaceId: string): boolean => menuAvailable && menu?.spaceId === spaceId;
  const renderDeleteMenu = (spaceId: string) => isMenuOpen(spaceId) ? (
    <div
      ref={menuRef}
      role="menu"
      aria-label="Space actions"
      tabIndex={-1}
      className="absolute right-2xs top-[calc(100%+var(--space-2xs))] z-50 min-w-44 rounded-control border border-border-muted bg-surface p-2xs shadow-soft"
      onBlur={(event) => {
        if (!menuRef.current?.contains(event.relatedTarget as Node | null)) closeMenu(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          closeMenu();
        }
      }}
    >
      <button
        ref={menuItemRef}
        type="button"
        role="menuitem"
        className="w-full rounded-control px-sm py-xs text-left text-danger hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        onClick={(event) => {
          requestDelete(spaceId, menu?.invoker ?? event.currentTarget);
          closeMenu(false);
        }}
      >
        {currentSpace?.membershipStatus === "closed" ? "Remove from this device" : currentSpace && isSpaceForgetTarget(currentSpace) ? "Forget Space…" : "Delete Space…"}
      </button>
    </div>
  ) : null;

  return { eligible, isMenuOpen, openDeleteMenu, handleSpaceButtonKeyDown, renderDeleteMenu, requestDelete };
};

const eventTargetAcceptsTextInput = (target: EventTarget): boolean =>
  target instanceof HTMLElement && (
    target.isContentEditable || target instanceof HTMLInputElement
    || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement
  );
