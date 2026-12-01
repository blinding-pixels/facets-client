import { useRef, type KeyboardEvent } from "react";
import { FacetsIcon, type FacetsIconName } from "../../../../ui/primitives/FacetsIcon";
import type { SpaceOverviewSurfaceId, SurfaceTab } from "../../types";

interface SpaceOverviewTabsProps {
  activeSurface: SpaceOverviewSurfaceId;
  onChange: (surface: SpaceOverviewSurfaceId) => void;
  tabs: SurfaceTab<SpaceOverviewSurfaceId>[];
}

const tabBaseClassName =
  "inline-flex min-h-[var(--control-height)] items-center justify-center gap-2xs rounded-control border border-border-muted px-sm py-xs font-bold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const tabClassName = `${tabBaseClassName} bg-surface text-text-secondary`;
const activeTabClassName = `${tabBaseClassName} selected-ribbon`;
const spaceOverviewTabIconNames: Record<SpaceOverviewSurfaceId, FacetsIconName> = {
  calendar: "calendar",
  files: "files",
  hub: "home-line",
  reminders: "alarm",
  tasks: "tasks",
  timeline: "timeline"
};

export const SpaceOverviewTabs = ({ activeSurface, onChange, tabs }: SpaceOverviewTabsProps) => {
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const focusSurface = (surface: SpaceOverviewSurfaceId): void => {
    onChange(surface);
    tabRefs.current[surface]?.focus();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number): void => {
    const nextIndex =
      event.key === "ArrowRight"
        ? (index + 1) % tabs.length
        : event.key === "ArrowLeft"
          ? (index - 1 + tabs.length) % tabs.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? tabs.length - 1
              : null;

    if (nextIndex === null) {
      return;
    }

    event.preventDefault();
    focusSurface(tabs[nextIndex].id);
  };

  return (
    <nav aria-label="Space overview surfaces">
      <div role="tablist" aria-label="Space overview surfaces" className="flex flex-wrap items-center gap-xs">
        {tabs.map((tab, index) => {
          const selected = tab.id === activeSurface;
          return (
            <button
              key={tab.id}
              ref={(element) => {
                tabRefs.current[tab.id] = element;
              }}
              type="button"
              id={`space-overview-tab-${tab.id}`}
              role="tab"
              aria-selected={selected}
              aria-controls={`space-overview-panel-${tab.id}`}
              tabIndex={selected ? 0 : -1}
              className={selected ? activeTabClassName : tabClassName}
              onClick={() => focusSurface(tab.id)}
              onKeyDown={(event) => handleKeyDown(event, index)}
            >
              <FacetsIcon name={spaceOverviewTabIconNames[tab.id]} />
              <span>{tab.label}</span>
            </button>
          );
        })}
      </div>
    </nav>
  );
};
