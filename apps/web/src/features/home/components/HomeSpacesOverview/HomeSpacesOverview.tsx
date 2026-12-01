import type { HomeSpaceOverviewItem } from "../../types";
import { HomeSpaceRow } from "./HomeSpaceRow";

interface HomeSpacesOverviewProps {
  onCreateSpace: () => void;
  spaces: HomeSpaceOverviewItem[];
}

const homeActionClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const HomeSpacesOverview = ({ onCreateSpace, spaces }: HomeSpacesOverviewProps) => (
  <section className="rounded-panel border border-border-muted bg-surface-container p-md" aria-labelledby="spaces-overview-heading">
    <div className="flex items-center justify-between gap-md">
      <h2 id="spaces-overview-heading" className="m-0 font-serif text-heading-3 tracking-heading">Spaces</h2>
      <button type="button" className={homeActionClassName} onClick={onCreateSpace}>New Space</button>
    </div>
    <ul className="m-0 grid list-none gap-xs p-0">
      {spaces.map((space) => (
        <li key={space.id}>
          <HomeSpaceRow space={space} />
        </li>
      ))}
    </ul>
  </section>
);
