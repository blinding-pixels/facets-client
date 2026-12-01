import { useId, type Ref } from "react";
import type {
  AccountBootstrapStatusDto,
  RelayReadinessDto,
  QuerySpacesReadModelResponseDto,
  SyncStatusDto
} from "@facets/contracts";
import { deriveAccountStatusView } from "../../runtime";
import { useAccountStatusSyncLinkState } from "../../hooks/useAccountStatusSyncLinkState";
import { useOwnedSpaceBillingActions } from "../../hooks/useOwnedSpaceBillingActions";
import { AccountCloudSyncSection } from "../AccountCloudSyncSection";
import { AccountDevicesSection } from "../AccountDevicesSection";
import { AccountOwnedSpacesSection } from "../AccountOwnedSpacesSection";
import { AccountStorageSection } from "../AccountStorageSection";
import { AccountStatusSummary } from "../AccountStatusSummary";
import { DataBackupSettings } from "../DataBackupSettings";
import type { FacetsAccountAdapter } from "../../../../platform/account";
import type { FacetsBackupAdapter } from "../../../../platform/backup";
import type { SpacesAdapter } from "../../../../platform/spaces";
import type { StartSyncLinkFlow, SyncLinkFlowState } from "../../../sync-link";

interface AccountStatusPanelProps {
  accountAdapter?: FacetsAccountAdapter;
  backupAdapter?: FacetsBackupAdapter;
  isLoading: boolean;
  onCancelSyncLinkFlow: () => void;
  onStartSyncLinkFlow: StartSyncLinkFlow;
  relayStatus?: RelayReadinessDto | null;
  syncLinkFlow: SyncLinkFlowState;
  syncStatus?: SyncStatusDto | null;
  status: AccountBootstrapStatusDto | null;
  spacesAdapter?: SpacesAdapter;
  spacesSnapshot?: QuerySpacesReadModelResponseDto | null;
  headingRef?: Ref<HTMLHeadingElement>;
}

export const AccountStatusPanel = ({
  accountAdapter,
  backupAdapter,
  isLoading,
  onCancelSyncLinkFlow,
  onStartSyncLinkFlow,
  relayStatus,
  syncLinkFlow,
  syncStatus,
  status,
  spacesAdapter: providedSpacesAdapter,
  spacesSnapshot,
  headingRef,
}: AccountStatusPanelProps) => {
  const syncHintId = useId();
  const accountStatusView = deriveAccountStatusView(status);
  const syncLink = useAccountStatusSyncLinkState({
    onCancelSyncLinkFlow,
    onStartSyncLinkFlow,
    relayStatus,
    syncLinkFlow,
    syncStatus,
    status,
  });
  const ownedSpacesBilling = useOwnedSpaceBillingActions({
    onLinkAccount: () => void syncLink.openSyncLink(),
    spacesAdapter: providedSpacesAdapter,
  });

  if (isLoading) {
    return null;
  }

  if (!status) {
    return null;
  }

  return (
    <section
      className="grid gap-sm border-t border-border-muted pt-sm"
      aria-labelledby="account-status-heading"
    >
      <AccountStatusSummary
        headingRef={headingRef}
        status={status}
        view={accountStatusView}
      />

      <AccountCloudSyncSection
        canRetryUnavailable={syncLink.accountLinkState === "linked"}
        cloudStatus={syncLink.cloudStatus}
        linkMode={syncLink.linkMode}
        syncHintId={syncHintId}
        syncLinkChallenge={syncLink.syncLinkChallenge}
        syncLinkPending={syncLink.syncLinkPending}
        syncUnavailable={syncLink.syncUnavailable}
        onOpenSyncLink={() => void syncLink.openSyncLink()}
      />
      <AccountOwnedSpacesSection
        openingSpaceId={ownedSpacesBilling.openingSpaceId}
        spaces={spacesSnapshot?.spaces ?? []}
        statusMessage={ownedSpacesBilling.statusMessage}
        onManageBilling={(space) => void ownedSpacesBilling.openBilling(space)}
      />
      {accountAdapter ? <AccountDevicesSection accountAdapter={accountAdapter} /> : null}
      {accountAdapter ? <AccountStorageSection accountAdapter={accountAdapter} /> : null}
      {backupAdapter ? (
        <DataBackupSettings
          adapter={backupAdapter}
          cloudEnabled={syncLink.accountLinkState === "linked"}
          onLinkAccount={() => void syncLink.openSyncLink()}
        />
      ) : null}
      <p
        className={`m-0 text-label-sm text-text-secondary ${syncLink.panelMessage ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {syncLink.panelMessage ?? ""}
      </p>
    </section>
  );
};
