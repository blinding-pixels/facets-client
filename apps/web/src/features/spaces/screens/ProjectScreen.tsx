import { useReadMeasurementCommit } from "../../../platform/observability/performanceMeasurements";
import { SpaceReadOnlyStatus } from "../components/SpaceReadOnlyStatus";
import type { ReactNode } from "react";
import {
  SharedCalendarSurface,
  SharedRemindersSurface,
  SharedTasksSurface
} from "../../shared-surfaces";
import { ProjectHubPanel } from "../components/ProjectHubPanel";
import { ProjectRail } from "../components/ProjectRail";
import { ProjectScratchPadCapture } from "../components/ProjectScratchPadCapture";
import { ProjectTabs } from "../components/ProjectTabs";
import { StatePanel } from "../components/states";
import type { ProjectRuntimeState } from "../types";

interface ProjectScreenProps {
  documentsSurface: ReactNode;
  filesSurface: ReactNode;
  focused?: boolean;
  runtime: ProjectRuntimeState;
}

export const ProjectScreen = ({
  documentsSurface,
  filesSurface,
  focused = false,
  runtime
}: ProjectScreenProps) => {
  const unavailableState = runtime.unavailableState;
  const measurementRef = useReadMeasurementCommit(["space_read_model", "app_runtime_snapshot"], unavailableState === null);

  return (
    <div ref={measurementRef} className="grid gap-lg">
      {!runtime.isReadOnly && !focused ? (
        <ProjectScratchPadCapture
          activeProjectId={runtime.activeProjectId}
          runtime={runtime.scratchPadCapture}
          spaceId={runtime.spaceId}
        />
      ) : null}
      {runtime.isReadOnly ? (
        <SpaceReadOnlyStatus
          reason={runtime.readOnlyReason}
          cloudCleanupStatus={runtime.shellSpaces.find((space) => space.id === runtime.spaceId)?.cloudCleanupStatus}
          spaceName={runtime.shellSpaces.find((space) => space.id === runtime.spaceId)?.name}
        />
      ) : null}
      {unavailableState ? (
        <StatePanel
          actionLabel={unavailableState.returnHref === "/spaces" ? "Return to Spaces" : "Return to Space"}
          copy={unavailableState.copy}
          onAction={() => runtime.navigateToHref(unavailableState.returnHref)}
          title={unavailableState.heading}
        />
      ) : (
        <>
          {!focused ? (
            <ProjectRail
              activeProjectId={runtime.projectRail.activeProjectId}
              canReorder={!runtime.isReadOnly && runtime.canPublish === true}
              instructionText={runtime.isReadOnly || runtime.canPublish !== true
                ? "Left and Right arrows move between Projects."
                : runtime.projectRail.instructionText}
              isDeleting={runtime.projectRail.isDeleting}
              isReordering={runtime.projectRail.isReordering}
              items={runtime.projectRail.items}
              onDeleteProject={runtime.projectRail.onDeleteProject}
              onMoveProject={runtime.projectRail.onMoveProject}
              onSelectProject={runtime.projectRail.onSelectProject}
              parentSpaceLabel={runtime.parentSpaceLabel}
              reorderStatus={runtime.projectRail.reorderStatus}
            />
          ) : null}
          <ProjectTabs activeSurface={runtime.activeSurface} onChange={runtime.setActiveSurface} tabs={runtime.surfaceTabs} />

          <div
            id="project-section-panel-project-hub"
            role="tabpanel"
            aria-labelledby="project-section-tab-project-hub"
            hidden={runtime.activeSurface !== "project-hub"}
            tabIndex={0}
          >
            <ProjectHubPanel
              onMarkNotificationRead={runtime.markProjectHubNotificationRead}
              onNavigate={runtime.navigateToHref}
              onSelectActivityFilter={runtime.setProjectHubActivityFilter}
              projectName={runtime.activeProjectName ?? "Project"}
              state={runtime.hubState}
            />
          </div>

          <div
            id="project-section-panel-documents"
            role="tabpanel"
            aria-labelledby="project-section-tab-documents"
            hidden={runtime.activeSurface !== "documents"}
            tabIndex={0}
          >
            {documentsSurface}
          </div>

          <div
            id="project-section-panel-calendar"
            role="tabpanel"
            aria-labelledby="project-section-tab-calendar"
            hidden={runtime.activeSurface !== "calendar"}
            tabIndex={0}
          >
            <SharedCalendarSurface readOnly={runtime.canPublish !== true} runtime={runtime.sharedSurfaceRuntime} />
          </div>

          <div
            id="project-section-panel-tasks"
            role="tabpanel"
            aria-labelledby="project-section-tab-tasks"
            hidden={runtime.activeSurface !== "tasks"}
            tabIndex={0}
          >
            <SharedTasksSurface readOnly={runtime.canPublish !== true} state={runtime.sharedSurfaceRuntime.tasks} />
          </div>

          <div
            id="project-section-panel-reminders"
            role="tabpanel"
            aria-labelledby="project-section-tab-reminders"
            hidden={runtime.activeSurface !== "reminders"}
            tabIndex={0}
          >
            <SharedRemindersSurface readOnly={runtime.canPublish !== true} state={runtime.sharedSurfaceRuntime.reminders} />
          </div>

          <div
            id="project-section-panel-files"
            role="tabpanel"
            aria-labelledby="project-section-tab-files"
            hidden={runtime.activeSurface !== "files"}
            tabIndex={0}
          >
            {filesSurface}
          </div>
        </>
      )}
    </div>
  );
};
