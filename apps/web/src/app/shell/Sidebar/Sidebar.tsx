import type { QuerySpacesReadModelResponseDto } from "@facets/contracts";
import { FacetsMark } from "../../../ui/primitives/FacetsMark";
import type { ShellContextKind, ShellProfile, ShellSpaceItem } from "../types";
import { SidebarPrimaryNav } from "./SidebarPrimaryNav";
import { SidebarProfile } from "./SidebarProfile";
import { SidebarSyncLine } from "./SidebarSyncLine";
import { SidebarSpacesNav } from "./SidebarSpacesNav";
import { useSpaceSyncStops } from "./useSpaceSyncStops";

interface SidebarProps {
  activeContext: ShellContextKind;
  activeSpaceId?: string | null;
  activeSpaceName?: string | null;
  onCreateProject?: () => void;
  onCreateSpace: () => void;
  onDeleteSpace?: (space: ShellSpaceItem, invoker?: HTMLElement | null) => void;
  onOpenSearch: () => void;
  onSelectContext: (context: ShellContextKind) => void;
  onSelectSpace: (spaceId: string) => void;
  profile: ShellProfile;
  profileMenuLabel: string;
  searchExpanded?: boolean;
  spaces: ShellSpaceItem[];
  spacesSnapshot?: QuerySpacesReadModelResponseDto | null;
}

export const Sidebar = ({
  activeContext,
  activeSpaceId,
  activeSpaceName,
  onCreateProject,
  onCreateSpace,
  onDeleteSpace,
  onOpenSearch,
  onSelectContext,
  onSelectSpace,
  profile,
  profileMenuLabel,
  searchExpanded,
  spaces,
  spacesSnapshot
}: SidebarProps) => {
  const syncNotes = useSpaceSyncStops(spaces);
  return (
    <aside
      id="shell-sidebar"
      className="sidebar-fold grid h-screen w-[var(--sidebar-width-expanded)] shrink-0 grid-rows-[auto_auto_minmax(0,1fr)_auto_auto] gap-md overflow-y-auto p-sm text-text"
      aria-label="Sidebar navigation"
    >
      <div className="flex items-center gap-xs px-xs">
        <FacetsMark />
        <span className="facets-wordmark facets-wordmark-text">Facets</span>
      </div>
      <SidebarPrimaryNav
        activeContext={activeContext}
        onOpenSearch={onOpenSearch}
        onSelectContext={onSelectContext}
        searchExpanded={searchExpanded}
      />
      <SidebarSpacesNav
        activeSpaceId={activeSpaceId}
        activeSpaceName={activeSpaceName}
        onCreateProject={onCreateProject}
        onCreateSpace={onCreateSpace}
        onDeleteSpace={onDeleteSpace}
        onSelectSpace={onSelectSpace}
        spaces={spaces}
        syncNotes={syncNotes}
      />
      <SidebarSyncLine />
      <SidebarProfile
        menuLabel={profileMenuLabel}
        onDeleteSpace={onDeleteSpace}
        profile={profile}
        spaces={spaces}
        spacesSnapshot={spacesSnapshot}
      />
    </aside>
  );
};
