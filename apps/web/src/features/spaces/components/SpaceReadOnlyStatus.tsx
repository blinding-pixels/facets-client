import { useEffect, useId, useRef } from "react";
import type { ShellSpaceItem, SpaceMembershipStatusDto } from "@facets/contracts";

interface SpaceReadOnlyStatusProps {
  reason?: Exclude<SpaceMembershipStatusDto, "active">;
  cloudCleanupStatus?: ShellSpaceItem["cloudCleanupStatus"];
  spaceName?: string;
}

const cloudCleanupCopy = (
  status: NonNullable<ShellSpaceItem["cloudCleanupStatus"]>,
  spaceName: string
): string => {
  switch (status) {
    case "in-progress":
      return "Cleaning up this Space's cloud files. You can remove it from this device when that finishes.";
    case "done":
      return "This Space's cloud files are removed.";
    case "needs-attention":
      return `Facets couldn't remove ${spaceName}'s files from the cloud.`;
  }
};

export const SpaceReadOnlyStatus = ({ reason, cloudCleanupStatus, spaceName }: SpaceReadOnlyStatusProps) => {
  const headingId = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const closed = reason === "closed";

  useEffect(() => {
    if (closed && (document.activeElement === null || document.activeElement === document.body)) {
      headingRef.current?.focus();
    }
  }, [closed]);

  return (
    <section role="status" aria-labelledby={headingId} className="grid gap-xs rounded-panel border border-border-muted bg-surface-highest p-md">
      <h2 ref={headingRef} id={headingId} tabIndex={-1} className="m-0 font-serif text-heading-3 tracking-heading">
        {closed ? "This Space is closed" : "Collaboration access denied"}
      </h2>
      {closed && cloudCleanupStatus ? (
        <p className="m-0 text-label-sm text-text-secondary">
          {cloudCleanupCopy(cloudCleanupStatus, spaceName ?? "this Space")}
        </p>
      ) : null}
      <p className="m-0 text-body-sm text-text-secondary">
        {closed
          ? "Its owner closed it for every member. This is the local copy as it existed when it closed. It is read-only."
          : `${reason === "device-revoked" ? "This device was revoked." : "You’re no longer a member."} This is the local copy of the Space as it existed when access ended. It is read-only.`}
      </p>
    </section>
  );
};
