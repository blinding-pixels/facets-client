import { useRef, type KeyboardEvent } from "react";
import type { ShellSection, ShellSectionId } from "@facets/contracts";
import { FacetsIcon, type FacetsIconName } from "../../../../ui/primitives/FacetsIcon";

interface HomeSectionNavigationProps {
  activeSection: ShellSectionId;
  label: string;
  onSectionChange: (section: ShellSectionId) => void;
  sections: ShellSection[];
}

const tabBaseClassName =
  "inline-flex min-h-[calc(var(--space-xl)+var(--space-sm))] items-center gap-xs rounded-control border border-transparent px-sm py-xs font-bold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const tabClassName = `${tabBaseClassName} bg-surface-low text-text-secondary`;
const activeTabClassName = `${tabBaseClassName} selected-ribbon`;
const sectionIconNames: Record<ShellSectionId, FacetsIconName> = {
  calendar: "calendar",
  hub: "home-line",
  reminders: "alarm",
  timeline: "activity",
  tasks: "tasks",
};

export const HomeSectionNavigation = ({
  activeSection,
  label,
  onSectionChange,
  sections,
}: HomeSectionNavigationProps) => {
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const focusSection = (section: ShellSection): void => {
    onSectionChange(section.id);
    tabRefs.current[section.id]?.focus();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number): void => {
    const keyMap: Partial<Record<string, number>> = {
      ArrowRight: (index + 1) % sections.length,
      ArrowLeft: (index - 1 + sections.length) % sections.length,
      Home: 0,
      End: sections.length - 1,
    };
    const nextIndex = keyMap[event.key];
    if (nextIndex === undefined) {
      return;
    }
    event.preventDefault();
    focusSection(sections[nextIndex]);
  };

  return (
    <nav aria-label={label}>
      <div role="tablist" aria-label={label} className="flex flex-wrap items-center gap-xs">
        {sections.map((section, index) => {
          const selected = activeSection === section.id;
          return (
            <button
              key={section.id}
              ref={(element) => {
                tabRefs.current[section.id] = element;
              }}
              type="button"
              id={`home-section-tab-${section.id}`}
              role="tab"
              aria-selected={selected}
              aria-controls={`home-section-panel-${section.id}`}
              tabIndex={selected ? 0 : -1}
              className={selected ? activeTabClassName : tabClassName}
              onClick={() => focusSection(section)}
              onKeyDown={(event) => handleKeyDown(event, index)}
            >
              <FacetsIcon name={sectionIconNames[section.id]} />
              {section.label}
            </button>
          );
        })}
      </div>
    </nav>
  );
};
