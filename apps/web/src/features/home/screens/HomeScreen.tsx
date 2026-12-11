import { useReadMeasurementCommit } from "../../../platform/observability/performanceMeasurements";
import { HOME_SHELL_SECTIONS, type ShellSectionId } from "@facets/contracts";
import type { StreamViewModel } from "../../stream";
import { HomeHubPanel } from "../components/HomeHubPanel";
import { HomeSectionNavigation } from "../components/HomeSectionNavigation";
import { HomeSectionPanel } from "../components/HomeSectionPanel";
import { HomeStreamView } from "../components/HomeStreamView";
import { DailyBrief } from "../components/DailyBrief";
import type { HomeOperationalSurfaceStatus, HomeRuntime } from "../runtime";
import type { HomeSpaceOverviewItem } from "../types";
import {
  SharedCalendarSurface,
  SharedRemindersSurface,
  SharedTasksSurface,
  type SharedSurfaceItemRef,
  type SharedSurfaceRuntime
} from "../../shared-surfaces";

interface HomeStreamSpaceOption {
  id: string;
  label: string;
}

interface HomeScreenProps {
  activeSection: ShellSectionId;
  onSectionChange: (section: ShellSectionId) => void;
  onCreateSpace: () => void;
  onOpenQuickThoughts: () => void;
  onSelectSpace: (spaceId: string) => void;
  onOpenItem: (item: SharedSurfaceItemRef) => void;
  runtime: HomeRuntime;
  sharedSurfaceRuntime: SharedSurfaceRuntime;
  operationalSurfaceStatus: HomeOperationalSurfaceStatus;
  operationalSurfacesReady: boolean;
  spaces: HomeSpaceOverviewItem[];
  streamRuntime: StreamViewModel;
  streamSpaceOptions?: HomeStreamSpaceOption[];
}

export const HomeScreen = ({
  activeSection,
  onSectionChange,
  onCreateSpace,
  onOpenQuickThoughts,
  onSelectSpace,
  onOpenItem,
  runtime,
  sharedSurfaceRuntime,
  operationalSurfaceStatus,
  operationalSurfacesReady,
  spaces,
  streamRuntime,
  streamSpaceOptions
}: HomeScreenProps) => {
  const measurementRef = useReadMeasurementCommit(
    operationalSurfacesReady
      ? ["home", "app_runtime_snapshot", "space_operational_data"]
      : ["home", "app_runtime_snapshot"],
    true
  );
  return (
    <div ref={measurementRef} className="grid gap-lg">
      <HomeSectionNavigation
        activeSection={activeSection}
        label="Home sections"
        onSectionChange={onSectionChange}
        sections={[...HOME_SHELL_SECTIONS]}
      />

      <HomeSectionPanel activeSection={activeSection} section="hub">
        <DailyBrief
          surfaceStatus={operationalSurfaceStatus}
          viewModel={runtime.dailyBrief}
          reminders={sharedSurfaceRuntime.reminders}
          changeItem={sharedSurfaceRuntime.changeItem}
          onOpenItem={onOpenItem}
        />
        <HomeHubPanel
          onCreateSpace={onCreateSpace}
          onOpenQuickThoughts={onOpenQuickThoughts}
          onSelectSpace={onSelectSpace}
          runtime={runtime}
          spaces={spaces}
        />
      </HomeSectionPanel>

      <HomeSectionPanel activeSection={activeSection} section="calendar">
        <SharedCalendarSurface runtime={sharedSurfaceRuntime} />
      </HomeSectionPanel>

      <HomeSectionPanel activeSection={activeSection} section="tasks">
        <SharedTasksSurface state={sharedSurfaceRuntime.tasks} />
      </HomeSectionPanel>

      <HomeSectionPanel activeSection={activeSection} section="reminders">
        <SharedRemindersSurface state={sharedSurfaceRuntime.reminders} />
      </HomeSectionPanel>

      <HomeSectionPanel activeSection={activeSection} section="timeline">
        <HomeStreamView
          projection={streamRuntime.projection}
          onFilterChange={streamRuntime.setFilter}
          onSortModeChange={streamRuntime.setSortMode}
          onSpaceChange={streamRuntime.setSpaceId}
          selectedSpaceId={streamRuntime.spaceId}
          spaceOptions={streamSpaceOptions}
        />
      </HomeSectionPanel>
    </div>
  );
};
