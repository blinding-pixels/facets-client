import { operationalTodayItemsLabel } from "../../../shared-surfaces";
import type { HomeSpaceOverviewItem } from "../../types";

interface HomeSpaceRowProps {
  space: HomeSpaceOverviewItem;
}

export const HomeSpaceRow = ({ space }: HomeSpaceRowProps) => {
  const statusLabel =
    space.membershipStatus === "closed"
      ? "Closed"
      : space.membershipStatus === "joining"
        ? "Joining"
        : space.membershipStatus === "removed" || space.membershipStatus === "device-revoked"
          ? "Access denied"
          : operationalTodayItemsLabel(space.today);

  return (
    <div className="flex min-h-[var(--control-height)] w-full items-center justify-between gap-md rounded-control border border-border-muted bg-surface px-sm py-xs text-text">
      <strong>{space.name}</strong>
      {statusLabel ? <span>{statusLabel}</span> : null}
    </div>
  );
};
