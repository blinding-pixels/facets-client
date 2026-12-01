import { useCallback, useEffect, useRef, useState } from "react";
import type {
  AccountBootstrapStatusDto,
  AccountLinkStateDto,
  RelayReadinessDto,
  SyncLinkChallengeDto,
  SyncStatusDto
} from "@facets/contracts";
import type { CloudSyncStatus } from "../components/AccountCloudSyncSection";
import { syncLinkWebsiteBaseUrl } from "../../../platform/account/syncLinkBaseUrl";
import { syncLinkFailure, type FailureMeaning } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import type {
  StartSyncLinkFlow,
  SyncLinkFlowOutcome,
  SyncLinkFlowState
} from "../../sync-link";
import {
  cloudStatusFromAccountLinkState,
  cloudStatusFromSyncLinkReason,
  isAccountLinkMode,
  isSettledLocalLinkOutcome,
} from "./accountStatusSyncLinkStatus";

interface UseAccountStatusSyncLinkStateOptions {
  onCancelSyncLinkFlow: () => void;
  onStartSyncLinkFlow: StartSyncLinkFlow;
  relayStatus?: RelayReadinessDto | null;
  syncLinkFlow: SyncLinkFlowState;
  syncStatus?: SyncStatusDto | null;
  status: AccountBootstrapStatusDto | null;
}

interface AccountStatusSyncLinkState {
  accountLinkState: AccountLinkStateDto;
  cloudStatus: CloudSyncStatus;
  linkMode: "sync" | "account-link";
  panelMessage: string | null;
  syncLinkChallenge: SyncLinkChallengeDto | null;
  syncLinkPending: boolean;
  syncUnavailable: boolean;
  openSyncLink: () => Promise<void>;
}

export const useAccountStatusSyncLinkState = ({
  onCancelSyncLinkFlow,
  onStartSyncLinkFlow,
  relayStatus,
  syncLinkFlow,
  syncStatus,
  status
}: UseAccountStatusSyncLinkStateOptions): AccountStatusSyncLinkState => {
  const [syncLinkPending, setSyncLinkPending] = useState(false);
  const [syncLinkChallenge, setSyncLinkChallenge] = useState<SyncLinkChallengeDto | null>(null);
  const [cloudStatus, setCloudStatus] = useState<CloudSyncStatus>("local-only");
  const [panelMessage, setPanelMessage] = useState<string | null>(null);
  const isMountedRef = useRef(true);
  const report = useFailureReport();
  const openSyncLinkRef = useRef<() => Promise<void>>(async () => undefined);
  const handledSyncLinkOutcomeRef = useRef<SyncLinkFlowOutcome | null>(null);
  const ignoreNextCancelledOutcomeRef = useRef(false);
  const accountLinkState: AccountLinkStateDto = status?.accountLink.state ?? "not-linked";
  const linkMode = isAccountLinkMode(accountLinkState)
    ? "account-link"
    : "sync";

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const showLinkFailure = useCallback(
    (failure: FailureMeaning) => {
      setPanelMessage(report(failure, {
        retry: { label: "Try again", run: () => { void openSyncLinkRef.current(); } },
      }));
    },
    [report],
  );

  const applySyncLinkOutcome = useCallback(
    (outcome: SyncLinkFlowOutcome) => {
      handledSyncLinkOutcomeRef.current = outcome;
      setSyncLinkChallenge(null);
      setSyncLinkPending(false);

      if (outcome.status === "cancelled") {
        setCloudStatus(
          cloudStatusFromAccountLinkState(accountLinkState, syncStatus, relayStatus),
        );
        setPanelMessage(null);
        return;
      }

      if (outcome.status === "completed") {
        setCloudStatus("sync-enabled");
        setPanelMessage(
          linkMode === "account-link"
            ? "Account linked."
            : "Sync turned on.",
        );
        return;
      }

      setCloudStatus(cloudStatusFromSyncLinkReason(outcome.reason));
      showLinkFailure(syncLinkFailure(outcome.reason));
    },
    [accountLinkState, linkMode, relayStatus, showLinkFailure, syncStatus],
  );

  useEffect(() => {
    if (!syncLinkFlow.inFlight || !syncLinkFlow.challenge) {
      return;
    }
    setSyncLinkChallenge(syncLinkFlow.challenge);
    setSyncLinkPending(false);
    ignoreNextCancelledOutcomeRef.current = false;
    setCloudStatus("sync-link-pending");
    setPanelMessage(
      linkMode === "account-link"
        ? "Finish linking in your browser."
        : "Finish turning on sync in your browser.",
    );
  }, [linkMode, syncLinkFlow.challenge, syncLinkFlow.inFlight]);

  useEffect(() => {
    const outcome = syncLinkFlow.outcome;
    if (!outcome) {
      handledSyncLinkOutcomeRef.current = null;
      ignoreNextCancelledOutcomeRef.current = false;
      return;
    }
    if (handledSyncLinkOutcomeRef.current === outcome) {
      return;
    }
    if (
      outcome.status === "cancelled" &&
      ignoreNextCancelledOutcomeRef.current
    ) {
      ignoreNextCancelledOutcomeRef.current = false;
      handledSyncLinkOutcomeRef.current = outcome;
      return;
    }
    applySyncLinkOutcome(outcome);
  }, [applySyncLinkOutcome, syncLinkFlow.outcome]);

  useEffect(() => {
    if (!status?.onboardingComplete || !status?.bindingStatement) {
      if (syncLinkFlow.inFlight) {
        onCancelSyncLinkFlow();
      }
      setCloudStatus("local-only");
      setSyncLinkChallenge(null);
      setSyncLinkPending(false);
      return;
    }
    if (
      syncLinkChallenge &&
      (syncLinkChallenge.facetsAccountId !== status.account?.facetsAccountId ||
        syncLinkChallenge.deviceId !== status.account?.deviceId)
    ) {
      ignoreNextCancelledOutcomeRef.current = true;
      onCancelSyncLinkFlow();
      setCloudStatus("sync-link-rejected");
      setSyncLinkChallenge(null);
      setSyncLinkPending(false);
      showLinkFailure(syncLinkFailure("sync-link-stale"));
      return;
    }
    if (!syncLinkChallenge) {
      const derivedCloudStatus = cloudStatusFromAccountLinkState(
        accountLinkState,
        syncStatus,
        relayStatus,
      );
      if (
        derivedCloudStatus !== cloudStatus &&
        !(
          derivedCloudStatus === "local-only" &&
          isSettledLocalLinkOutcome(cloudStatus)
        )
      ) {
        setCloudStatus(derivedCloudStatus);
      }
      if (
        derivedCloudStatus === "sync-enabled" &&
        panelMessage &&
        cloudStatus !== "sync-enabled" &&
        isSettledLocalLinkOutcome(cloudStatus)
      ) {
        setPanelMessage(null);
      }
    }
  }, [
    accountLinkState,
    cloudStatus,
    onCancelSyncLinkFlow,
    panelMessage,
    showLinkFailure,
    status?.account?.deviceId,
    status?.account?.facetsAccountId,
    status?.bindingStatement,
    status?.onboardingComplete,
    relayStatus,
    syncLinkChallenge,
    syncLinkFlow.inFlight,
    syncStatus,
  ]);

  const openSyncLink = useCallback(async () => {
    if (syncLinkPending || !status?.onboardingComplete) {
      return;
    }
    setSyncLinkPending(true);
    setSyncLinkChallenge(null);
    try {
      const outcome = await onStartSyncLinkFlow({
        openRequest: {
          websiteBaseUrl: syncLinkWebsiteBaseUrl(),
          prefillEmail: status.profile?.email ?? null,
        },
        onChallengeReady: (challenge) => {
          if (!isMountedRef.current) {
            return;
          }
          setSyncLinkChallenge(challenge);
          setSyncLinkPending(false);
          setCloudStatus("sync-link-pending");
          setPanelMessage(
            linkMode === "account-link"
              ? "Finish linking in your browser."
              : "Finish turning on sync in your browser.",
          );
        },
      });
      if (!isMountedRef.current || outcome.status === "cancelled") {
        return;
      }
      applySyncLinkOutcome(outcome);
    } catch {
      if (!isMountedRef.current) {
        return;
      }
      setSyncLinkChallenge(null);
      setCloudStatus("sync-link-unavailable");
      showLinkFailure(syncLinkFailure(null));
    } finally {
      if (isMountedRef.current) {
        setSyncLinkPending(false);
      }
    }
  }, [
    applySyncLinkOutcome,
    showLinkFailure,
    linkMode,
    onStartSyncLinkFlow,
    status?.onboardingComplete,
    status?.profile?.email,
    syncLinkPending,
  ]);

  useEffect(() => {
    openSyncLinkRef.current = openSyncLink;
  }, [openSyncLink]);

  return {
    accountLinkState,
    cloudStatus,
    linkMode,
    panelMessage,
    syncLinkChallenge,
    syncLinkPending,
    syncUnavailable: !status?.onboardingComplete || !status?.bindingStatement,
    openSyncLink
  };
};
