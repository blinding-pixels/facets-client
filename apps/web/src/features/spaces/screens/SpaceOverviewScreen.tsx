import { useReadMeasurementCommit } from "../../../platform/observability/performanceMeasurements";
import { SpaceReadOnlyStatus } from "../components/SpaceReadOnlyStatus";
import { PendingInviteInbox } from "../components/PendingInviteInbox";
import { SpaceBillingStatusPanel } from "../components/SpaceBillingStatusPanel";
import { SpaceStoragePanel } from "../components/SpaceStoragePanel";
import { SpaceHubPanel } from "../components/SpaceHubPanel";
import { SpaceInvitePanel } from "../components/SpaceInvitePanel";
import { SpaceDangerZonePanel } from "../components/SpaceDangerZonePanel";
import { SpaceLifecycleStatusPanel } from "../components/SpaceLifecycleStatusPanel";
import { SpaceMembersPanel } from "../components/SpaceMembersPanel";
import { SpaceOverviewTabs } from "../components/SpaceOverviewTabs";
import { SpaceProjectsPanel } from "../components/SpaceProjectsPanel";
import { SpaceRollupPanel } from "../components/SpaceRollupPanel";
import { SpaceTimelinePanel } from "../components/SpaceTimelinePanel";
import { StatePanel } from "../components/states";
import type { SpaceOverviewRuntimeState } from "../types";
import { SharedCalendarSurface, SharedRemindersSurface, SharedTasksSurface } from "../../shared-surfaces";
import { ProjectFilesSurface, useFilesRuntime } from "../../files";

interface SpaceOverviewScreenProps {
  runtime: SpaceOverviewRuntimeState;
}

export const SpaceOverviewScreen = ({ runtime }: SpaceOverviewScreenProps) => {
  const unavailableState = runtime.unavailableState;
  const measurementRef = useReadMeasurementCommit(["space_read_model", "app_runtime_snapshot"], unavailableState === null);
  const filesRuntime = useFilesRuntime({
    shown: runtime.activeOverviewSurface === "files",
    target: runtime.filesTarget,
    selectedFileId: runtime.activeOverviewSurface === "files" ? runtime.activeFileId : null,
    onSelectFile: runtime.activeOverviewSurface === "files" ? runtime.setActiveFileId : undefined
  });

  return (
    <div ref={measurementRef} className="grid gap-lg">
      {unavailableState ? (
        <StatePanel
          actionLabel="Go to Home"
          copy={unavailableState.copy}
          onAction={() => runtime.navigateToHref(unavailableState.returnHref)}
          title={unavailableState.heading}
        />
      ) : (
        <>
          {runtime.isReadOnly ? (
            <SpaceReadOnlyStatus
              reason={runtime.readOnlyReason}
              cloudCleanupStatus={runtime.shellSpaces.find((space) => space.id === runtime.spaceId)?.cloudCleanupStatus}
              spaceName={runtime.spaceName}
            />
          ) : null}
          <SpaceOverviewTabs
            activeSurface={runtime.activeOverviewSurface}
            onChange={runtime.setActiveOverviewSurface}
            tabs={runtime.overviewTabs}
          />

        <div
          id="space-overview-panel-hub"
          role="tabpanel"
          aria-labelledby="space-overview-tab-hub"
          hidden={runtime.activeOverviewSurface !== "hub"}
          tabIndex={0}
          className="grid gap-lg"
        >
          <SpaceHubPanel rollup={runtime.rollup} spaceName={runtime.spaceName} />
          {!runtime.isReadOnly ? <SpaceBillingStatusPanel billingStatus={runtime.billingStatus} /> : null}
          {!runtime.isReadOnly ? <SpaceStoragePanel shown={runtime.activeOverviewSurface === "hub"} spaceId={runtime.spaceId} /> : null}
          {!runtime.isReadOnly ? <SpaceLifecycleStatusPanel status={runtime.lifecycleStatus} /> : null}
          <SpaceRollupPanel rollup={runtime.rollup} />
          <SpaceProjectsPanel onNavigate={runtime.navigateToHref} projects={runtime.projects} />
          {!runtime.isReadOnly ? <SpaceMembersPanel
            manualVerification={runtime.manualVerification}
            memberStatusMessage={runtime.memberStatusMessage}
            members={runtime.members}
            openInvites={runtime.openInvites}
            onBeginVerification={(memberId) => void runtime.beginManualVerification(memberId)}
            onRemove={runtime.removeMember}
            onUpdateRole={runtime.updateMemberRole}
          /> : null}
          {!runtime.isReadOnly ? <PendingInviteInbox inbox={runtime.pendingInvites} /> : null}
          {!runtime.isReadOnly ? <SpaceInvitePanel invite={runtime.invite} /> : null}
          {<SpaceDangerZonePanel
            membershipStatus={runtime.readOnlyReason}
            cloudCleanupStatus={runtime.shellSpaces.find((space) => space.id === runtime.spaceId)?.cloudCleanupStatus}
            canDelete={runtime.canDelete}
            onDelete={runtime.requestDeleteSpace}
            spaceName={runtime.spaceName}
          />}
        </div>

        <div
          id="space-overview-panel-timeline"
          role="tabpanel"
          aria-labelledby="space-overview-tab-timeline"
          hidden={runtime.activeOverviewSurface !== "timeline"}
          tabIndex={0}
        >
          <SpaceTimelinePanel state={runtime.timelineState} />
        </div>

        <div
          id="space-overview-panel-calendar"
          role="tabpanel"
          aria-labelledby="space-overview-tab-calendar"
          hidden={runtime.activeOverviewSurface !== "calendar"}
          tabIndex={0}
        >
          <SharedCalendarSurface readOnly={runtime.canPublish !== true} runtime={runtime.sharedSurfaceRuntime} />
        </div>

        <div
          id="space-overview-panel-tasks"
          role="tabpanel"
          aria-labelledby="space-overview-tab-tasks"
          hidden={runtime.activeOverviewSurface !== "tasks"}
          tabIndex={0}
        >
          <SharedTasksSurface readOnly={runtime.canPublish !== true} state={runtime.sharedSurfaceRuntime.tasks} />
        </div>

        <div
          id="space-overview-panel-reminders"
          role="tabpanel"
          aria-labelledby="space-overview-tab-reminders"
          hidden={runtime.activeOverviewSurface !== "reminders"}
          tabIndex={0}
        >
          <SharedRemindersSurface readOnly={runtime.canPublish !== true} state={runtime.sharedSurfaceRuntime.reminders} />
        </div>

        <div
          id="space-overview-panel-files"
          role="tabpanel"
          aria-labelledby="space-overview-tab-files"
          hidden={runtime.activeOverviewSurface !== "files"}
          tabIndex={0}
        >
          <ProjectFilesSurface closed={runtime.isReadOnly} readOnly={runtime.canPublish !== true} runtime={filesRuntime} />
        </div>
          </>
      )}
    </div>
  );
};
