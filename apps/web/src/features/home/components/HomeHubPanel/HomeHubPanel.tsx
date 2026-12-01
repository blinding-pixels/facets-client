import type { HomeRuntime } from "../../runtime";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";
import { HomeHubRow } from "./HomeHubRow";

interface HomeHubPanelProps {
  onCreateSpace: () => void;
  runtime: HomeRuntime;
}

const homeHubActionClassName =
  "inline-flex min-h-[var(--control-height)] items-center gap-2xs rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const HomeHubPanel = ({ onCreateSpace, runtime }: HomeHubPanelProps) => (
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
          <HomeHubRow row={row} />
        </li>
      ))}
    </ul>
  </section>
);
