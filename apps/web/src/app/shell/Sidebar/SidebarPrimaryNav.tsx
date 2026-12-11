import { devicePlatform } from "../../../platform/shell";
import { FacetsIcon } from "../../../ui/primitives/FacetsIcon";
import type { ShellContextKind } from "../types";

interface SidebarPrimaryNavProps {
  activeContext: ShellContextKind;
  onOpenSearch: () => void;
  onSelectContext: (context: ShellContextKind) => void;
  searchExpanded?: boolean;
}

const sidebarRowBaseClassName =
  "grid min-h-[var(--control-height)] w-full grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-xs rounded-control border border-border-muted px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const sidebarRowClassName = `${sidebarRowBaseClassName} bg-surface hover:bg-(--color-row-hover)`;
const activeSidebarRowClassName = `${sidebarRowBaseClassName} selected-ribbon`;

export const SidebarPrimaryNav = ({
  activeContext,
  onOpenSearch,
  onSelectContext,
  searchExpanded = false
}: SidebarPrimaryNavProps) => (
  <div className="grid gap-xs">
    <button
      type="button"
      className={activeContext === "home" ? activeSidebarRowClassName : sidebarRowClassName}
      aria-current={activeContext === "home" ? "page" : undefined}
      onClick={() => onSelectContext("home")}
    >
      <FacetsIcon name="home" />
      <span>Home</span>
    </button>
    <button
      type="button"
      className={sidebarRowClassName}
      aria-controls="shell-search-overlay"
      aria-expanded={searchExpanded}
      aria-haspopup="dialog"
      aria-keyshortcuts={devicePlatform.ariaShortcut("K")}
      data-shell-search-trigger="true"
      onClick={onOpenSearch}
    >
      <FacetsIcon name="search" />
      <span>Search</span>
      <kbd aria-hidden="true">{devicePlatform.shortcut("K")}</kbd>
    </button>
    <button
      type="button"
      className={activeContext === "space" || activeContext === "project" ? activeSidebarRowClassName : sidebarRowClassName}
      aria-current={activeContext === "space" || activeContext === "project" ? "page" : undefined}
      onClick={() => onSelectContext("space")}
    >
      <FacetsIcon name="spaces" />
      <span>Spaces</span>
    </button>
  </div>
);
