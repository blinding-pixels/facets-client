import type { HomeRuntime } from "../../runtime";
import type { HomeSpaceOverviewItem } from "../../types";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";
import { operationalTodayItemsLabel } from "../../../shared-surfaces";
import { HomeHubRow } from "./HomeHubRow";
import { INBOX_ROW_ID } from "../../runtime/homeHubRows";

interface HomeHubPanelProps {
  onCreateSpace: () => void;
  onOpenQuickThoughts: () => void;
  onSelectSpace: (spaceId: string) => void;
  runtime: Pick<HomeRuntime, "hubRows">;
  spaces: HomeSpaceOverviewItem[];
}

const homeHubActionClassName =
  "inline-flex min-h-[var(--control-height)] items-center gap-2xs rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const spaceStatusLabel = (space: HomeSpaceOverviewItem | undefined): string | null => {
  if (!space) return null;
  if (space.membershipStatus === "closed") return "Closed";
  if (space.membershipStatus === "joining") return "Joining";
  if (space.membershipStatus === "removed" || space.membershipStatus === "device-revoked") return "Access denied";
  return operationalTodayItemsLabel(space.today);
};

export const HomeHubPanel = ({ onCreateSpace, onOpenQuickThoughts, onSelectSpace, runtime, spaces }: HomeHubPanelProps) => (
  <section className="mt-lg grid gap-md" aria-labelledby="home-hub-heading">
    <div className="flex items-center justify-between gap-md">
      <h2 id="home-hub-heading" className="m-0 font-serif text-heading-3 tracking-heading">Hub</h2>
      <button type="button" className={homeHubActionClassName} onClick={onCreateSpace}>
        <FacetsIcon name="plus" />
        <span>New Space</span>
      </button>
    </div>
    <ul className="m-0 grid list-none gap-xs p-0">
      {runtime.hubRows.map((row) => (
        <li key={row.id}>
          <HomeHubRow
            row={row}
            status={spaceStatusLabel(spaces.find((space) => space.id === row.id))}
            onOpen={() => (row.id === INBOX_ROW_ID ? onOpenQuickThoughts() : onSelectSpace(row.id))}
          />
        </li>
      ))}
    </ul>
  </section>
);
