import { useId, useRef } from "react";
import { isSpaceCleanupInProgress, isSpaceForgetTarget, useSpaceDeleteMenu } from "../../../features/spaces/runtime/useSpaceDeleteMenu";
import { FacetsIcon } from "../../../ui/primitives/FacetsIcon";
import type { ShellSpaceItem } from "../types";

interface SidebarSpacesNavProps {
  activeSpaceId?: string | null;
  activeSpaceName?: string | null;
  onCreateProject?: () => void;
  onCreateSpace: () => void;
  onDeleteSpace?: (space: ShellSpaceItem, invoker?: HTMLElement | null) => void;
  onSelectSpace: (spaceId: string) => void;
  spaces: ShellSpaceItem[];
  syncNotes?: Readonly<Record<string, string>>;
}

const toneClassNames: Record<ShellSpaceItem["colorTone"], string> = {
  primary: "bg-primary",
  blue: "bg-(--facet-indigo)",
  green: "bg-(--facet-moss)",
  muted: "bg-text-secondary"
};

const sidebarActionClassName =
  "grid min-h-[var(--control-height)] w-full items-center gap-xs rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const sidebarRowBaseClassName =
  "relative grid min-h-[var(--control-height)] grid-cols-[minmax(0,1fr)_auto] items-center gap-2xs rounded-control border border-border-muted p-2xs text-text";
const sidebarRowClassName = `${sidebarRowBaseClassName} bg-surface hover:bg-(--color-row-hover)`;
const activeSidebarRowClassName = `${sidebarRowBaseClassName} selected-ribbon`;

const sidebarSpaceButtonClassName =
  "grid min-h-[calc(var(--control-height)-var(--space-2xs)-var(--space-2xs))] min-w-0 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-xs rounded-control px-xs py-2xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const sidebarIconButtonClassName =
  "grid h-[calc(var(--control-height)-var(--space-2xs)-var(--space-2xs))] w-[calc(var(--control-height)-var(--space-2xs)-var(--space-2xs))] place-items-center rounded-control border border-transparent text-text-secondary hover:border-danger/35 hover:text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const sidebarHeaderClassName =
  "grid min-h-[var(--control-height)] w-full grid-cols-[auto_minmax(0,1fr)] items-center gap-xs rounded-control border border-border-muted bg-surface px-sm py-xs text-left font-bold text-text";

export const SidebarSpacesNav = ({
  activeSpaceId,
  activeSpaceName,
  onCreateProject,
  onCreateSpace,
  onDeleteSpace,
  onSelectSpace,
  spaces,
  syncNotes = {}
}: SidebarSpacesNavProps) => {
  const cleanupDescriptionId = useId();
  const newSpaceButtonRef = useRef<HTMLButtonElement | null>(null);

  const { eligible, isMenuOpen, openDeleteMenu, handleSpaceButtonKeyDown, renderDeleteMenu, requestDelete } = useSpaceDeleteMenu({
    spaces,
    canDelete: (space) => Boolean(space.canDelete),
    onDelete: onDeleteSpace,
    fallbackFocusRef: newSpaceButtonRef
  });

  return (
    <nav aria-label="Spaces" className="flex min-h-0 flex-col gap-xs">
      <div className={sidebarHeaderClassName}>
        <FacetsIcon name="caret-down" />
        <span>Spaces</span>
      </div>
      {spaces.some(isSpaceCleanupInProgress) ? (
        <p id={cleanupDescriptionId} className="sr-only">Cloud cleanup is in progress. Removal is available when cleanup finishes.</p>
      ) : null}
      <ul className="m-0 grid list-none gap-xs overflow-auto p-0">
        {spaces.map((space) => {
          const deleteAvailable = eligible(space);
          const syncNote = syncNotes[space.id];
          return (
            <li key={space.id}>
              <div
                role="group"
                aria-label={`${space.name} Space actions`}
                className={space.id === activeSpaceId ? activeSidebarRowClassName : sidebarRowClassName}
              >
                <button
                  type="button"
                  className={sidebarSpaceButtonClassName}
                  aria-current={space.id === activeSpaceId ? "page" : undefined}
                  aria-label={space.membershipStatus === "closed" && isSpaceCleanupInProgress(space)
                      ? `${space.name}. Cleaning up; read-only local copy while its cloud files are removed.`
                    : space.membershipStatus === "closed"
                      ? `${space.name}. Closed; read-only local copy because its owner closed the Space.`
                    : space.membershipStatus === "removed"
                      ? `${space.name}. Access denied; read-only local copy because you are no longer a member.`
                    : space.membershipStatus === "device-revoked"
                      ? `${space.name}. Access denied; read-only local copy because this device was revoked.`
                    : space.membershipStatus === "joining"
                      ? `${space.name}. Joining; opens as soon as it arrives.`
                    : syncNote
                      ? `${space.name}. ${syncNote}`
                    : space.name}
                  aria-keyshortcuts={deleteAvailable ? "Delete Backspace Shift+F10" : undefined}
                  aria-haspopup={deleteAvailable ? "menu" : undefined}
                  aria-expanded={deleteAvailable ? isMenuOpen(space.id) : undefined}
                  onContextMenu={(event) => {
                    if (!deleteAvailable) {
                      return;
                    }
                    event.preventDefault();
                    openDeleteMenu(space, event.currentTarget);
                  }}
                  onClick={() => onSelectSpace(space.id)}
                  onKeyDown={(event) => handleSpaceButtonKeyDown(event, space)}
                >
                  <span className={`inline-block h-xs w-xs rounded-full ${toneClassNames[space.colorTone]}`} aria-hidden="true" />
                  <span className="min-w-0 truncate">{space.name}</span>
                  {space.membershipStatus === "closed" || space.membershipStatus === "removed" || space.membershipStatus === "device-revoked" || space.membershipStatus === "joining" ? (
                    <span className="text-label-sm text-text-secondary">
                      {space.membershipStatus === "closed" ? (isSpaceCleanupInProgress(space) ? "Cleaning up" : "Closed") : space.membershipStatus === "joining" ? "Joining" : "Access denied"}
                    </span>
                  ) : null}
                  {syncNote ? (
                    <span className="col-start-2 col-end-4 text-label-sm text-text-secondary">{syncNote}</span>
                  ) : null}
                </button>
                {deleteAvailable || (onDeleteSpace && isSpaceCleanupInProgress(space)) ? (
                  <button
                    type="button"
                    disabled={isSpaceCleanupInProgress(space)}
                  aria-describedby={isSpaceCleanupInProgress(space) ? cleanupDescriptionId : undefined}
                  aria-label={space.membershipStatus === "closed" ? `Remove ${space.name} from this device` : `${isSpaceForgetTarget(space) ? "Forget" : "Delete"} ${space.name}`}
                    className={sidebarIconButtonClassName}
                    tabIndex={-1}
                    onClick={(event) => requestDelete(space.id, event.currentTarget)}
                  >
                    <FacetsIcon name="trash" />
                  </button>
                ) : null}
                {renderDeleteMenu(space.id)}
              </div>
            </li>
          );
        })}
      </ul>
      {onCreateProject && spaces.find((space) => space.id === activeSpaceId)?.membershipStatus !== "closed" ? (
        <button
          type="button"
          aria-label={`New Project in ${activeSpaceName ?? "current Space"}`}
          className={`${sidebarActionClassName} grid-cols-[auto_minmax(0,1fr)]`}
          onClick={onCreateProject}
        >
          <FacetsIcon name="plus" />
          <span>New Project</span>
        </button>
      ) : null}
      <button
        ref={newSpaceButtonRef}
        type="button"
        className={`${sidebarActionClassName} grid-cols-[auto_minmax(0,1fr)]`}
        onClick={onCreateSpace}
      >
        <FacetsIcon name="plus" />
        <span>New Space</span>
      </button>
    </nav>
  );
};
