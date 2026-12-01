import type { ReactNode } from "react";
import type { ShellSectionId } from "@facets/contracts";

interface HomeSectionPanelProps {
  activeSection: ShellSectionId;
  children: ReactNode;
  section: ShellSectionId;
}

export const HomeSectionPanel = ({ activeSection, children, section }: HomeSectionPanelProps) => {
  const isActive = activeSection === section;

  return (
    <div
      id={`home-section-panel-${section}`}
      role="tabpanel"
      aria-labelledby={`home-section-tab-${section}`}
      hidden={!isActive}
      aria-hidden={!isActive}
      tabIndex={-1}
    >
      {children}
    </div>
  );
};
