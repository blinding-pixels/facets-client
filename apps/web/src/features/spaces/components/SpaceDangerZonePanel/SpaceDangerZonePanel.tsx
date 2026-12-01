import { canDeleteOrForgetSpace, isSpaceForgetTarget, isSpaceCleanupInProgress } from "../../runtime/useSpaceDeleteMenu";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";

interface SpaceDangerZonePanelProps {
  canDelete: boolean;
  membershipStatus?: string;
  cloudCleanupStatus?: "in-progress" | "done" | "needs-attention";
  onDelete: (invoker?: HTMLElement | null) => void;
  spaceName: string;
}

export const SpaceDangerZonePanel = ({
  canDelete,
  membershipStatus,
  cloudCleanupStatus,
  onDelete,
  spaceName
}: SpaceDangerZonePanelProps) => {
  const cleanupInProgress = isSpaceCleanupInProgress({ membershipStatus, cloudCleanupStatus });
  const forget = isSpaceForgetTarget({ membershipStatus });
  if (!canDeleteOrForgetSpace({ canDelete, membershipStatus })) {
    return null;
  }

  return (
    <section
      className="grid gap-sm rounded-panel border border-danger/35 bg-surface p-md"
      aria-labelledby="space-danger-zone-heading"
    >
      <div className="grid gap-2xs">
        <h3 id="space-danger-zone-heading" className="m-0 text-heading-4 font-bold">
          {membershipStatus === "closed" ? "Remove" : forget ? "Forget" : "Delete"} {spaceName}
        </h3>
        <p className="m-0 text-body-sm text-text-secondary">
          {forget ? "Remove the local copy of this Space from this device." : "Permanently remove this Space, its Projects, member access, and cloud-backed files."}
        </p>
      </div>
      {cleanupInProgress ? <p role="status" className="m-0 text-body-sm text-text-secondary">Cloud cleanup is in progress. This Space can be removed when cleanup finishes.</p> : null}
      <div>
        <button
          type="button"
          disabled={cleanupInProgress}
          className="inline-grid min-h-[var(--control-height)] grid-cols-[auto_auto] items-center gap-xs rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={(event) => onDelete(event.currentTarget)}
        >
          <FacetsIcon name="trash" />
          <span>{membershipStatus === "closed" ? "Remove from this device" : forget ? "Forget Space" : "Delete Space"}</span>
        </button>
      </div>
    </section>
  );
};
