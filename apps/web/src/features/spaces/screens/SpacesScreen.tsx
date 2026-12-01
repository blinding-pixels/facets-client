import { OwnMemberReturnNotices } from "../components/OwnMemberReturnNotices";
import { PendingInviteInbox } from "../components/PendingInviteInbox";
import { SpacesList } from "../components/SpacesList";
import type { SpacesRuntimeState } from "../types";

interface SpacesScreenProps {
  createSpaceRequestId?: number;
  runtime: SpacesRuntimeState;
}

export const SpacesScreen = ({ createSpaceRequestId = 0, runtime }: SpacesScreenProps) => (
  <div className="grid gap-lg">
    {runtime.listUnavailableDescription ? (
      <p className="m-0 text-body-sm text-text-secondary" role="status" aria-live="polite">
        {runtime.listUnavailableDescription}
      </p>
    ) : null}
    <OwnMemberReturnNotices notices={runtime.ownMemberReturns} />
    <PendingInviteInbox inbox={runtime.pendingInvites} />
    <SpacesList
      createSpaceRequestId={createSpaceRequestId}
      onCreateSpace={runtime.createSpace}
      onDeleteSpace={runtime.requestDeleteSpace}
      onNavigate={runtime.navigateToHref}
      spaces={runtime.spaces}
    />
  </div>
);
