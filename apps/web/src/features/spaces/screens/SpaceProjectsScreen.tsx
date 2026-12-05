import { SpaceReadOnlyStatus } from "../components/SpaceReadOnlyStatus";
import { ProjectCreationForm } from "../components/ProjectCreationForm";
import { SpaceProjectsPanel } from "../components/SpaceProjectsPanel";
import { StatePanel } from "../components/states";
import type { SpaceProjectsRuntimeState } from "../types";

interface SpaceProjectsScreenProps {
  createProjectRequested?: boolean;
  onCreateProjectRequestConsumed?: () => void;
  runtime: SpaceProjectsRuntimeState;
}

export const SpaceProjectsScreen = ({
  createProjectRequested,
  onCreateProjectRequestConsumed,
  runtime
}: SpaceProjectsScreenProps) => {
  const unavailableState = runtime.unavailableState;

  return (
    <div className="grid gap-lg">
      {unavailableState ? (
        <StatePanel
          actionLabel="Return to Spaces"
          copy={unavailableState.copy}
          onAction={() => runtime.navigateToHref(unavailableState.returnHref)}
          title={unavailableState.heading}
        />
      ) : (
        <>
          {runtime.isReadOnly ? (
            <SpaceReadOnlyStatus reason={runtime.readOnlyReason} cloudCleanupStatus={runtime.cloudCleanupStatus} spaceName={runtime.contextLabel} />
          ) : null}
          {!runtime.isReadOnly && runtime.canPublish ? <div className="grid justify-items-end gap-xs">
            <ProjectCreationForm
              firstProject={runtime.projects.length === 0}
              onCreateProject={runtime.createProject}
              onOpenRequestConsumed={onCreateProjectRequestConsumed}
              openRequested={createProjectRequested}
            />
          </div> : null}
          <SpaceProjectsPanel onNavigate={runtime.navigateToHref} projects={runtime.projects} />
        </>
      )}
    </div>
  );
};
