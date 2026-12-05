import type {
  AccountBootstrapStatusDto,
  RecoveryPhraseFlowResultDto,
  SaveProfileRegistrationIntentRequestDto,
} from "@facets/contracts";
import { useEffect, useRef, useState } from "react";
import { AccountEntryChoice, type AccountRecoveryChoice } from "../components/AccountEntryChoice";
import { FinalizeProfileStep } from "../components/FinalizeProfileStep";
import { OnboardingFrame, type OnboardingStepId } from "../components/OnboardingFrame";
import { UnlockKeyStep } from "../components/UnlockKeyStep";
import { ProfileRegistrationStep } from "../components/ProfileRegistrationStep";
import { RecoveryPhraseStep } from "../components/RecoveryPhraseStep";
import { formatSyncLinkUnavailableReason } from "../../sync-link";
import { syncLinkWebsiteBaseUrl } from "../../../platform/account/syncLinkBaseUrl";
import type { StartSyncLinkFlow } from "../../sync-link";

interface OnboardingScreenProps {
  errorMessage?: string | null;
  onBeginBootstrap: (
    request: SaveProfileRegistrationIntentRequestDto
  ) => Promise<unknown>;
  onCompleteOnboardingProfile: (
    request: SaveProfileRegistrationIntentRequestDto,
    options?: { refresh?: boolean }
  ) => Promise<unknown>;
  onCreateUnlockKey: () => Promise<unknown>;
  onRefreshStatus?: () => Promise<void>;
  onRevealRecoveryPhrase: () => Promise<RecoveryPhraseFlowResultDto>;
  onLinkThisDevice?: () => void;
  recovery?: AccountRecoveryChoice;
  onStartSyncLinkFlow: StartSyncLinkFlow;
  status: AccountBootstrapStatusDto | null;
}

export const OnboardingScreen = ({
  errorMessage,
  onBeginBootstrap,
  onCompleteOnboardingProfile,
  onCreateUnlockKey,
  onRefreshStatus,
  onRevealRecoveryPhrase,
  onLinkThisDevice,
  recovery,
  onStartSyncLinkFlow,
  status
}: OnboardingScreenProps) => {
  const [stagedProfileIntent, setStagedProfileIntent] =
    useState<SaveProfileRegistrationIntentRequestDto | null>(null);
  const [hasStarted, setHasStarted] = useState(false);
  const [hasBegunBootstrap, setHasBegunBootstrap] = useState(false);
  const [isCreatingUnlockKey, setIsCreatingUnlockKey] = useState(false);
  const [finishAction, setFinishAction] = useState<"local" | "sync" | null>(
    null
  );
  const [localOnboardingCompletedForSync, setLocalOnboardingCompletedForSync] =
    useState(false);
  const [syncMessage, setSyncMessage] = useState<string | null>(null);
  const isMountedRef = useRef(true);
  const unlockKeyRequestInFlightRef = useRef(false);
  const finishRequestInFlightRef = useRef(false);
  const activeStep = activeOnboardingStep(status, hasStarted, hasBegunBootstrap, stagedProfileIntent);
  const completedSteps = completedOnboardingSteps(status, stagedProfileIntent);
  const isFinishing = finishAction !== null;
  const isOpeningSync = finishAction === "sync";

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const setSyncMessageIfMounted = (message: string) => {
    if (isMountedRef.current) {
      setSyncMessage(message);
    }
  };

  const createUnlockKey = async () => {
    if (unlockKeyRequestInFlightRef.current) {
      return;
    }
    unlockKeyRequestInFlightRef.current = true;
    setIsCreatingUnlockKey(true);
    try {
      await onCreateUnlockKey();
    } catch {
    } finally {
      unlockKeyRequestInFlightRef.current = false;
      setIsCreatingUnlockKey(false);
    }
  };
  const finishLocalOnly = async (
    request: SaveProfileRegistrationIntentRequestDto
  ) => {
    if (finishRequestInFlightRef.current) {
      return;
    }
    finishRequestInFlightRef.current = true;
    setFinishAction("local");
    try {
      if (localOnboardingCompletedForSync) {
        await onRefreshStatus?.();
        return;
      }
      await onCompleteOnboardingProfile(request);
    } catch {
    } finally {
      finishRequestInFlightRef.current = false;
      if (isMountedRef.current) {
        setFinishAction(null);
      }
    }
  };
  const finishAndOpenSyncLink = async (
    request: SaveProfileRegistrationIntentRequestDto
  ) => {
    if (finishRequestInFlightRef.current) {
      return;
    }
    finishRequestInFlightRef.current = true;
    setFinishAction("sync");
    try {
      if (!localOnboardingCompletedForSync) {
        await onCompleteOnboardingProfile(request, { refresh: false });
        if (isMountedRef.current) {
          setLocalOnboardingCompletedForSync(true);
        }
      }
      const outcome = await onStartSyncLinkFlow({
        openRequest: {
          websiteBaseUrl: syncLinkWebsiteBaseUrl(),
          prefillEmail: request.profile.email ?? null
        },
        onChallengeReady: (challenge) => {
          setSyncMessageIfMounted(
            `Finish turning on sync in your browser. Link code ${challenge.shortCode}.`
          );
        }
      });
      if (!isMountedRef.current || outcome.status === "cancelled") {
        return;
      }
      if (outcome.status === "completed") {
        setSyncMessageIfMounted("Sync is on.");
        await onRefreshStatus?.();
        return;
      }
      setSyncMessageIfMounted(
        formatSyncLinkUnavailableReason(outcome.reason)
      );
    } catch {
      if (isMountedRef.current) {
        setSyncMessageIfMounted("Couldn't turn on sync.");
      }
    } finally {
      finishRequestInFlightRef.current = false;
      if (isMountedRef.current) {
        setFinishAction(null);
      }
    }
  };
  let content;
  if (!status || status.localBootstrapState === "uninitialized") {
    content = hasBegunBootstrap ? (
      <UnlockKeyStep
        isCreating={isCreatingUnlockKey}
        onComplete={() => {
          void createUnlockKey();
        }}
      />
    ) : !hasStarted ? (
      <AccountEntryChoice
        onBeginSetup={() => setHasStarted(true)}
        onLinkThisDevice={onLinkThisDevice}
        recovery={recovery}
      />
    ) : (
      <ProfileRegistrationStep
        description="Name this local profile."
        heading="What's your name?"
        initialRequest={stagedProfileIntent}
        onSubmit={async (request) => {
          setStagedProfileIntent(request);
          try {
            await onBeginBootstrap(request);
            if (isMountedRef.current) {
              setHasBegunBootstrap(true);
            }
          } catch {
          }
        }}
        submitLabel="Next"
        status={status ?? emptyStatus}
      />
    );
  } else if (status.localBootstrapState === "binding-unlock-key") {
    content = (
      <UnlockKeyStep
        isCreating={isCreatingUnlockKey}
        onComplete={() => {
          void createUnlockKey();
        }}
      />
    );
  } else if (status.localBootstrapState === "bootstrap-failed") {
    content = (
      <OnboardingStatusStep
        heading="Account setup needs attention"
        message="Setting up Facets didn't finish."
        tone="danger"
      />
    );
  } else if (status.recoveryPhrase.confirmedAt) {
    content = stagedProfileIntent ? (
      <FinalizeProfileStep
        draft={stagedProfileIntent}
        isFinishing={isFinishing}
        isOpeningSync={isOpeningSync}
        onEnableSync={() => {
          void finishAndOpenSyncLink(stagedProfileIntent);
        }}
        onFinishLocalOnly={() => {
          void finishLocalOnly(stagedProfileIntent);
        }}
        syncMessage={syncMessage}
      />
    ) : (
      <ProfileRegistrationStep
        description="Confirm the local profile for this vault."
        heading="What's your name?"
        onSubmit={(request) => {
          setStagedProfileIntent(request);
        }}
        submitLabel="Continue"
        status={status}
      />
    );
  } else {
    content = (
      <RecoveryPhraseStep
        onReveal={onRevealRecoveryPhrase}
        status={status}
      />
    );
  }

  return (
    <OnboardingFrame
      activeStep={activeStep}
      completedSteps={completedSteps}
      errorMessage={errorMessage}
    >
      {content}
    </OnboardingFrame>
  );
};

interface OnboardingStatusStepProps {
  heading: string;
  message: string;
  tone?: "default" | "danger";
}

const OnboardingStatusStep = ({
  heading,
  message,
  tone = "default"
}: OnboardingStatusStepProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section className="grid gap-md" aria-labelledby="onboarding-status-heading">
      <div className="grid gap-sm">
        <h1
          ref={headingRef}
          id="onboarding-status-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          {heading}
        </h1>
        <p
          className={`m-0 text-label-sm ${tone === "danger" ? "text-danger" : "text-text-secondary"}`}
          role={tone === "danger" ? "alert" : "status"}
        >
          {message}
        </p>
      </div>
    </section>
  );
};

const emptyStatus: AccountBootstrapStatusDto = {
  retirementReason: null,
  firstRunStep: null,
  localBootstrapState: "uninitialized",
  onboardingComplete: false,
  account: null,
  bindingStatement: null,
  identityAssertion: null,
  recoveryPhrase: {
    state: "not-started",
    revealedAt: null,
    confirmedAt: null,
    challengeSlots: [],
    requiresFreshProof: true
  },
  accountLink: {
    state: "not-linked",
    unavailableReason: null,
    linkedAt: null
  },
  avatar: {
    state: "initials",
    previewDataUrl: null
  },
  profile: null
};

const activeOnboardingStep = (
  status: AccountBootstrapStatusDto | null,
  hasStarted: boolean,
  hasBegunBootstrap: boolean,
  stagedProfileIntent: SaveProfileRegistrationIntentRequestDto | null
): OnboardingStepId => {
  if (!status || status.localBootstrapState === "uninitialized") {
    return hasBegunBootstrap ? "unlock" : "profile";
  }
  if (status.localBootstrapState === "binding-unlock-key") {
    return "unlock";
  }
  if (status.localBootstrapState === "bootstrap-failed") {
    return "profile";
  }
  if (status.recoveryPhrase.confirmedAt || status.recoveryPhrase.state === "confirmed") {
    return stagedProfileIntent || hasStarted ? "finish" : "profile";
  }

  return "recovery";
};

const completedOnboardingSteps = (
  status: AccountBootstrapStatusDto | null,
  stagedProfileIntent: SaveProfileRegistrationIntentRequestDto | null
): OnboardingStepId[] => {
  const completed: OnboardingStepId[] = [];

  if (status && status.localBootstrapState !== "uninitialized") {
    completed.push("profile");
  } else if (stagedProfileIntent) {
    completed.push("profile");
  }

  if (
    status &&
    status.localBootstrapState !== "uninitialized" &&
    status.localBootstrapState !== "binding-unlock-key" &&
    status.localBootstrapState !== "bootstrap-failed"
  ) {
    completed.push("unlock");
  }

  if (status?.recoveryPhrase.confirmedAt || status?.recoveryPhrase.state === "confirmed") {
    completed.push("recovery");
  }

  if (status?.onboardingComplete) {
    completed.push("finish");
  }

  return completed;
};
