import { useRef, type KeyboardEvent } from "react";
import { FacetsIcon, type FacetsIconName } from "../../../../ui/primitives/FacetsIcon";
import type { ProjectSectionId, SurfaceTab } from "../../types";

interface ProjectTabsProps {
  activeSurface: ProjectSectionId;
  onChange: (surface: ProjectSectionId) => void;
  tabs: SurfaceTab<ProjectSectionId>[];
}

const tabBaseClassName =
  "inline-flex min-h-[var(--control-height)] items-center justify-center gap-2xs rounded-control border border-border-muted px-sm py-xs font-bold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const tabClassName = `${tabBaseClassName} bg-surface text-text-secondary`;
const activeTabClassName = `${tabBaseClassName} selected-ribbon`;
const projectTabIconNames: Record<ProjectSectionId, FacetsIconName> = {
  calendar: "calendar",
  documents: "documents",
  files: "files",
  "project-hub": "projects",
  reminders: "alarm",
  tasks: "tasks"
};

export const ProjectTabs = ({ activeSurface, onChange, tabs }: ProjectTabsProps) => {
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const focusSurface = (surface: ProjectSectionId): void => {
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
    <nav aria-label="Project-local surfaces">
      <div role="tablist" aria-label="Project-local surfaces" className="flex flex-wrap items-center gap-xs">
        {tabs.map((tab, index) => {
          const selected = tab.id === activeSurface;
          return (
            <button
              key={tab.id}
              ref={(element) => {
                tabRefs.current[tab.id] = element;
              }}
              type="button"
              id={`project-section-tab-${tab.id}`}
              role="tab"
              aria-selected={selected}
              aria-controls={`project-section-panel-${tab.id}`}
              tabIndex={selected ? 0 : -1}
              className={selected ? activeTabClassName : tabClassName}
              onClick={() => focusSurface(tab.id)}
              onKeyDown={(event) => handleKeyDown(event, index)}
            >
              <FacetsIcon name={projectTabIconNames[tab.id]} />
              <span>{tab.label}</span>
            </button>
          );
        })}
      </div>
    </nav>
  );
};
