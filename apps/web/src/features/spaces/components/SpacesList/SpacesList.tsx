import { useId, useRef } from "react";
import { isSpaceCleanupInProgress, isSpaceForgetTarget, useSpaceDeleteMenu } from "../../runtime/useSpaceDeleteMenu";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";
import { operationalTodayItemsLabel } from "../../../shared-surfaces";
import { SpaceCreationForm } from "../SpaceCreationForm";
import type { SpacesRouteSpaceViewModel } from "../../types";
import type { SpaceProjectMutationViewResult } from "../../types";

interface SpacesListProps {
  createSpaceRequestId?: number;
  onCreateSpace: (name: string) => Promise<SpaceProjectMutationViewResult>;
  onDeleteSpace: (space: SpacesRouteSpaceViewModel, invoker?: HTMLElement | null) => void;
  onNavigate: (href: string) => void;
  spaces: SpacesRouteSpaceViewModel[];
}

const actionClassName =
  "min-h-[var(--control-height)] rounded-control px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const rowClassName =
  "relative grid grid-cols-[minmax(0,1fr)_auto] items-center gap-xs rounded-control border border-border-muted bg-surface p-2xs hover:bg-(--color-row-hover)";

const iconButtonClassName =
  "grid h-[var(--control-height)] w-[var(--control-height)] place-items-center rounded-control border border-transparent text-text-secondary hover:border-danger/35 hover:text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const SpacesList = ({
  createSpaceRequestId = 0,
  onCreateSpace,
  onDeleteSpace,
  onNavigate,
  spaces
}: SpacesListProps) => {
  const cleanupDescriptionId = useId();
  const listRef = useRef<HTMLElement | null>(null);
  const { eligible, isMenuOpen, openDeleteMenu, handleSpaceButtonKeyDown, renderDeleteMenu, requestDelete } = useSpaceDeleteMenu({
    spaces, canDelete: (space) => space.canDelete, onDelete: onDeleteSpace, fallbackFocusRef: listRef
  });

  return (
    <section ref={listRef} tabIndex={-1} className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="spaces-list-heading">
      <div className="flex items-center justify-between gap-md">
        <div>
          <h2 id="spaces-list-heading" className="m-0 font-serif text-heading-3 tracking-heading">
            Collaboration Spaces
          </h2>
        </div>
        <SpaceCreationForm createRequestId={createSpaceRequestId} onCreateSpace={onCreateSpace} />
      </div>
      {spaces.some(isSpaceCleanupInProgress) ? (
        <p id={cleanupDescriptionId} className="sr-only">Cloud cleanup is in progress. Removal is available when cleanup finishes.</p>
      ) : null}
      <ul className="m-0 mt-md grid list-none gap-sm p-0">
        {spaces.map((space) => {
          const membershipLabel =
            space.membershipStatus === "closed"
              ? isSpaceCleanupInProgress(space) ? "Cleaning up" : "Closed"
              : space.membershipStatus === "joining"
                ? "Joining"
                : space.membershipStatus === "removed" || space.membershipStatus === "device-revoked"
                  ? "Access denied"
                  : null;
          const todayLabel = membershipLabel ? null : operationalTodayItemsLabel(space.today);
          return (
            <li key={space.id}>
              <div
                role="group"
                aria-label={`${space.name} Space actions`}
                className={rowClassName}
              >
                <button
                  type="button"
                  className={`${actionClassName} grid min-w-0 grid-cols-[minmax(0,1fr)_auto] items-center gap-sm`}
                  aria-label={`${space.name}${membershipLabel ? `. ${membershipLabel}; read-only local copy` : ""}${todayLabel ? `, ${todayLabel}` : ""}`}
                  aria-keyshortcuts={eligible(space) ? "Delete Backspace Shift+F10" : undefined}
                  aria-haspopup={eligible(space) ? "menu" : undefined}
                  aria-expanded={eligible(space) ? isMenuOpen(space.id) : undefined}
                  onContextMenu={(event) => {
                    if (!eligible(space)) {
                      return;
                    }
                    event.preventDefault();
                    openDeleteMenu(space, event.currentTarget);
                  }}
                  onClick={() => onNavigate(space.href)}
                  onKeyDown={(event) => handleSpaceButtonKeyDown(event, space)}
                >
                  <span className="truncate">{space.name}</span>
                  {membershipLabel ? <span className="text-label-sm text-text-secondary">{membershipLabel}</span> : null}
                  {todayLabel ? <span className="text-label-sm text-text-secondary">{todayLabel}</span> : null}
                </button>
                {eligible(space) || isSpaceCleanupInProgress(space) ? (
                  <button
                    type="button"
                    disabled={isSpaceCleanupInProgress(space)}
                    aria-describedby={isSpaceCleanupInProgress(space) ? cleanupDescriptionId : undefined}
                    aria-label={space.membershipStatus === "closed" ? `Remove ${space.name} from this device` : `${isSpaceForgetTarget(space) ? "Forget" : "Delete"} ${space.name}`}
                    className={iconButtonClassName}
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
    </section>
  );
};
