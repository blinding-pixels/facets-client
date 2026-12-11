import { Fragment, useEffect, useRef, useState, type ComponentProps, type ReactNode } from "react";
import type { AccountDeviceRefusalDto } from "@facets/contracts";
import { FirstSpaceStep, OnboardingScreen } from "../../features/onboarding";
import { useCreateSpace } from "../../features/spaces";
import { unreasonedFailure } from "../../platform/failures";
import { useFailureReport } from "../../ui/error-slip/useFailureReport";
import { AppStatusToast } from "../bootstrap/AppStatusToast";
import { stillSyncingLine } from "../../platform/runtime";
import { devicePlatform } from "../../platform/shell";
import { useAccountStatus } from "../providers/AccountStatusProvider";
import { formatAccountUnavailableReason } from "../providers/accountUnavailableReason";
import { useRuntimeStatus } from "../providers/RuntimeStatusProvider";
import { focusRouteTarget, routeFocusTarget } from "./routeReadyFocus";
import { BlossomStage, type BlossomTarget } from "../shell/blossom/BlossomCover";
import { DeferredRouteState } from "../shell/states/DeferredRouteState";
import { GrantRevokedShellState } from "../shell/states/GrantRevokedShellState";
import { KeptVaultShellState } from "../shell/states/KeptVaultShellState";
import { MoveToThisMacShellState } from "../shell/states/MoveToThisMacShellState";
import { LockedShellState } from "../shell/states/LockedShellState";
import { UnavailableShellState } from "../shell/states/UnavailableShellState";
import {
  recoveryRestoreStatusMessage,
  restoreStatusFromCommand,
  restoreStatusFromError,
} from "./recoveryRestoreStatus";

const localVaultKeptHere = (reason: string | null | undefined): boolean =>
  reason === "local-store-keychain-secret-missing" ||
  reason === "local-store-keychain-secret-mismatch" ||
  reason === "local-store-pair-inconsistent";

interface VaultActionFeedback {
  message: string;
  operation: "recovery" | "unlock";
}

const PreAuthRouteFrame = ({
  children,
  focusKey,
  onDesk,
}: {
  children: ReactNode;
  focusKey: string;
  onDesk: boolean;
}) => {
  const frameRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const frame = frameRef.current;
    if (!frame) {
      return;
    }

    const origin = document.activeElement;
    const timeoutId = window.setTimeout(() => {
      focusRouteTarget(origin, routeFocusTarget(frame), { preventScroll: true });
    }, 0);

    return () => {
      window.clearTimeout(timeoutId);
    };
  }, [focusKey]);

  return (
    <div ref={frameRef} className={`min-h-screen text-text font-sans ${onDesk ? "relative z-[46]" : "bg-bg"}`}>
      <main
        id="main-content"
        aria-label="Account setup"
        className={`mx-auto flex min-h-screen w-full max-w-[var(--account-setup-max-w)] items-start justify-center p-lg ${onDesk ? "pt-[calc(43vh+21vmin+var(--space-md))]" : ""}`}
      >
        <div className={`grid w-full gap-md ${onDesk ? "justify-items-center" : ""}`}>{children}</div>
      </main>
    </div>
  );
};

const unlockStatusMessageFromError = (error: unknown): string => {
  const reason =
    error instanceof Error ? error.message.toLowerCase() : String(error).toLowerCase();

  if (reason.includes("account-mismatch")) {
    return `${devicePlatform.ThisDevice}'s unlock key belongs to a different Facets account. The existing local data was not changed.`;
  }
  if (reason.includes("device-mismatch")) {
    return "This local data is bound to another device. Use recovery on this device before unlocking.";
  }
  if (reason.includes("portable-recovery-required")) {
    return "This copied data needs recovery before it can unlock on this device.";
  }
  if (reason.includes("secure-enclave-unavailable")) {
    return devicePlatform.hardwareRequirement;
  }
  if (reason.includes("platform-unlock-key-not-found") || reason.includes("wrap-decryption-failed")) {
    return `${devicePlatform.ThisDevice} doesn't hold the unlock key for this data. Use your recovery phrase to open it here.`;
  }
  if (reason.includes("timeout")) {
    return "The unlock prompt timed out. Try again.";
  }
  if (reason.includes("platform-unlock-cancelled") || reason.includes("authorization-failed")) {
    return `${devicePlatform.unlockMethod} wasn't confirmed. Try again.`;
  }
  if (reason.includes("platform-unlock-unavailable")) {
    return `Unlocking on ${devicePlatform.thisDevice} isn't available right now. Try again.`;
  }
  if (reason.includes("provider-unavailable")) {
    return "Unlocking is unavailable right now. Try again.";
  }
  if (reason.includes("main-store-missing")) {
    return "This device's local data is missing. Facets did not create a replacement store.";
  }

  return "Facets could not unlock your local data. Try again.";
};

const linkThisDeviceRefusalText: Record<AccountDeviceRefusalDto, string> = {
  "device-limit-reached": `Your account already uses Facets on five devices. Remove one, then link ${devicePlatform.thisDevice}.`,
  "code-invalid": "That isn't the code your other device shows. Check it and try again.",
  "code-expired": "That code expired. Show a new code on your other device and try again.",
  "code-used": "That code was already used. Show a new code on your other device and try again.",
  cancelled: `Linking ${devicePlatform.thisDevice} was cancelled. Nothing changed.`,
  "other-account": "That code is for a different Facets account than the one you signed in with.",
  "message-refused": "Your other device's answer couldn't be read. Show a new code and try again.",
  locked: "Unlock Facets on your other device, then try again.",
  "connection-required": "Linking needs the internet. Try again when you're online.",
  "not-one-of-your-devices": "Your other device isn't on your account any more. Link from one that is.",
  "this-device": `${devicePlatform.ThisDevice} is already linked.`,
  "removal-pending": "Your other device is being removed. Link from another device.",
  unavailable: `Linking ${devicePlatform.thisDevice} didn't finish. Try again.`,
};

export interface RuntimeGateViews {
  readonly frame: (content: ReactNode, focusKey: string, blossom: BlossomTarget) => ReactNode;
  readonly opening: (heading: string) => ReactNode;
  readonly unavailable: (props: ComponentProps<typeof UnavailableShellState>) => ReactNode;
  readonly keptVault: (props: ComponentProps<typeof KeptVaultShellState>) => ReactNode;
  readonly moveHere: (props: ComponentProps<typeof MoveToThisMacShellState>) => ReactNode;
  readonly locked: (props: ComponentProps<typeof LockedShellState>) => ReactNode;
  readonly grantRevoked: (props: ComponentProps<typeof GrantRevokedShellState>) => ReactNode;
  readonly onboarding: (props: ComponentProps<typeof OnboardingScreen>) => ReactNode;
  readonly firstSpace: (props: { onFinish: () => Promise<unknown> }) => ReactNode;
  readonly notifications: ((props: { errorMessage: string | null; onFinish: () => Promise<unknown> }) => ReactNode) | null;
}

const desktopGateViews: RuntimeGateViews = {
  frame: (content, focusKey, blossom) => (
    <>
      <BlossomStage target={blossom} />
      <PreAuthRouteFrame focusKey={focusKey} onDesk={blossom === "closed"}>{content}</PreAuthRouteFrame>
      <AppStatusToast />
    </>
  ),
  opening: (heading) => <DeferredRouteState heading={heading} />,
  unavailable: (props) => <UnavailableShellState {...props} />,
  keptVault: (props) => <KeptVaultShellState {...props} />,
  moveHere: (props) => <MoveToThisMacShellState {...props} />,
  locked: (props) => <LockedShellState {...props} />,
  grantRevoked: (props) => <GrantRevokedShellState {...props} />,
  onboarding: (props) => <OnboardingScreen {...props} />,
  firstSpace: ({ onFinish }) => <FirstSpaceRoute onFinish={onFinish} />,
  notifications: null,
};

export const AppRouterRuntimeGate = ({ children, feedbackDialogs, views }: {
  children: ReactNode;
  feedbackDialogs?: ReactNode;
  views?: Partial<RuntimeGateViews>;
}) => {
  const { runtimeStatus } = useRuntimeStatus();
  return <>
    <RuntimeGatedRoutes views={{ ...desktopGateViews, ...views }}>{children}</RuntimeGatedRoutes>
    <Fragment key={runtimeStatus?.authorityGeneration}>{feedbackDialogs}</Fragment>
  </>;
};

const FirstSpaceRoute = ({ onFinish }: { onFinish: () => Promise<unknown> }) => (
  <FirstSpaceStep onCreateSpace={useCreateSpace()} onFinish={onFinish} />
);

const RuntimeGatedRoutes = ({ children, views }: { children: ReactNode; views: RuntimeGateViews }) => {
  const {
    accountStatus,
    errorMessage: accountErrorMessage,
    isLoading: accountIsLoading,
    beginBootstrap,
    completeOnboardingProfile,
    createUnlockKey,
    finishFirstRunStep,
    refreshStatus: accountRefreshStatus,
    revealRecoveryPhrase,
    startSyncLinkFlow,
  } = useAccountStatus();
  const {
    errorMessage: runtimeErrorMessage,
    isLoading: runtimeIsLoading,
    lockedBootstrapErrorMessage,
    lockedBootstrapIsLoading,
    lockedBootstrapStatus,
    refreshLockedBootstrapStatus,
    refreshStatus: runtimeRefreshStatus,
    requestBootstrapRecovery,
    requestLinkThisDevice,
    requestMoveHere,
    requestSetAside,
    runtimeStatus,
    unlock,
  } = useRuntimeStatus();
  const reportFailure = useFailureReport();
  const [isRecoveringBootstrap, setIsRecoveringBootstrap] = useState(false);
  const [vaultActionFeedback, setVaultActionFeedback] =
    useState<VaultActionFeedback | null>(null);
  const recoveryRequestInFlightRef = useRef(false);
  const [isUnlocking, setIsUnlocking] = useState(false);
  const unlockRequestInFlightRef = useRef(false);
  const [isSettingAside, setIsSettingAside] = useState(false);
  const [isMovingHere, setIsMovingHere] = useState(false);

  const reportVaultFailure = (words: string, retry: () => Promise<void>) => {
    reportFailure(unreasonedFailure(words), {
      retry: { label: "Try again", run: () => void retry() },
    });
  };

  const moveAccountHere = async () => {
    if (isMovingHere || isSettingAside) {
      return;
    }
    setIsMovingHere(true);
    try {
      const command = await requestMoveHere();
      if (command.status !== "applied") {
        reportVaultFailure(formatAccountUnavailableReason(command.unavailableReason), moveAccountHere);
      }
    } catch {
      reportVaultFailure("Facets couldn't start moving your account here. Try again.", moveAccountHere);
    } finally {
      setIsMovingHere(false);
    }
  };

  const setUpThisMac = async () => {
    if (isSettingAside) {
      return;
    }
    setIsSettingAside(true);
    try {
      const command = await requestSetAside();
      if (command.status !== "applied") {
        reportVaultFailure(formatAccountUnavailableReason(command.unavailableReason), setUpThisMac);
      }
    } catch {
      reportVaultFailure("Facets couldn't move this data aside. Try again.", setUpThisMac);
    } finally {
      setIsSettingAside(false);
    }
  };

  const linkThisDevice = async () => {
    try {
      const result = await requestLinkThisDevice?.();
      if (result && result.status !== "applied") {
        reportVaultFailure(linkThisDeviceRefusalText[result.refusal ?? "unavailable"], linkThisDevice);
      }
    } catch {
      reportVaultFailure(linkThisDeviceRefusalText.unavailable, linkThisDevice);
    } finally {
      accountRefreshStatus();
    }
  };

  const recoverBootstrap = async () => {
    if (recoveryRequestInFlightRef.current) {
      return;
    }
    recoveryRequestInFlightRef.current = true;
    setIsRecoveringBootstrap(true);
    setVaultActionFeedback({
      message: recoveryRestoreStatusMessage({
        state: "restore-in-progress",
        failureReason: null,
        verifiedAt: null,
      }),
      operation: "recovery",
    });
    try {
      const command = await requestBootstrapRecovery();
      const status = restoreStatusFromCommand(command);
      if (status.state === "restore-confirmed") {
        setVaultActionFeedback({ message: recoveryRestoreStatusMessage(status), operation: "recovery" });
      } else {
        setVaultActionFeedback(null);
        reportVaultFailure(recoveryRestoreStatusMessage(status), recoverBootstrap);
      }
    } catch {
      setVaultActionFeedback(null);
      reportVaultFailure(recoveryRestoreStatusMessage(restoreStatusFromError()), recoverBootstrap);
    } finally {
      recoveryRequestInFlightRef.current = false;
      setIsRecoveringBootstrap(false);
    }
  };

  const firstRunStep = accountStatus?.firstRunStep ?? null;
  const askNotificationPermission = () => finishFirstRunStep("notifications").catch(() => undefined);
  const asksForNotifications = views.notifications === null;
  useEffect(() => {
    if (firstRunStep === "notifications" && asksForNotifications) {
      void askNotificationPermission();
    }
  }, [firstRunStep, asksForNotifications]);

  const onboardingScreen = views.onboarding({
    errorMessage: accountErrorMessage,
    onBeginBootstrap: (request) => beginBootstrap(request),
    onCreateUnlockKey: () => createUnlockKey(),
    onRefreshStatus: accountRefreshStatus,
    onRevealRecoveryPhrase: () => revealRecoveryPhrase(),
    onLinkThisDevice: linkThisDevice,
    recovery: {
      feedback: vaultActionFeedback,
      isRecovering: isRecoveringBootstrap,
      onRecover: () => {
        void recoverBootstrap();
      },
    },
    onStartSyncLinkFlow: startSyncLinkFlow,
    onCompleteOnboardingProfile: (request, options) =>
      completeOnboardingProfile(request, options),
    status: accountStatus,
  });

  const unlockLockedRuntime = async () => {
    if (unlockRequestInFlightRef.current) {
      return;
    }
    unlockRequestInFlightRef.current = true;
    setIsUnlocking(true);
    setVaultActionFeedback({
      message: "Unlocking Facets.",
      operation: "unlock",
    });
    try {
      const command = await unlock();
      setVaultActionFeedback(null);
      if (command.status !== "applied") {
        reportVaultFailure(
          unlockStatusMessageFromError(command.unavailableReason ?? command.status),
          unlockLockedRuntime,
        );
      }
    } catch (error) {
      setVaultActionFeedback(null);
      reportVaultFailure(unlockStatusMessageFromError(error), unlockLockedRuntime);
    } finally {
      unlockRequestInFlightRef.current = false;
      setIsUnlocking(false);
    }
  };

  const renderPreAuthState = (content: ReactNode, focusKey: string, blossom: BlossomTarget = null) =>
    views.frame(content, focusKey, blossom);

  if (runtimeIsLoading) {
    return renderPreAuthState(
      views.opening("Opening Facets"),
      "runtime-loading",
    );
  }

  if (!runtimeStatus && !runtimeErrorMessage) {
    return renderPreAuthState(
      views.opening("Opening Facets"),
      "runtime-opening",
    );
  }

  if (localVaultKeptHere(runtimeStatus?.unsupportedReason)) {
    return renderPreAuthState(
      views.keptVault({
        description: formatAccountUnavailableReason(runtimeStatus?.unsupportedReason),
        isSettingAside,
        isMovingHere,
        onMoveHere: () => {
          void moveAccountHere();
        },
        onSetUpThisMac: () => {
          void setUpThisMac();
        },
      }),
      `kept-vault:${runtimeStatus?.unsupportedReason}`,
    );
  }

  if (!runtimeStatus || runtimeStatus.unsupportedReason) {
    return renderPreAuthState(
      views.unavailable({
        description: runtimeStatus?.unsupportedReason
          ? formatAccountUnavailableReason(runtimeStatus.unsupportedReason)
          : (runtimeErrorMessage ?? "The desktop runtime is unavailable in this environment."),
        onRetry: () => {
          void runtimeRefreshStatus();
        },
      }),
      `runtime-unavailable:${runtimeStatus?.unsupportedReason ?? runtimeErrorMessage ?? "missing"}`,
    );
  }

  if (runtimeStatus.locked) {
    if (lockedBootstrapIsLoading && !lockedBootstrapStatus) {
      return renderPreAuthState(
        views.opening("Opening your account"),
        "locked:account-loading",
      );
    }

    if (lockedBootstrapErrorMessage && !lockedBootstrapStatus) {
      return renderPreAuthState(
        views.unavailable({
          description: lockedBootstrapErrorMessage,
          onRetry: () => {
            void refreshLockedBootstrapStatus();
          },
        }),
        `locked-bootstrap-unavailable:${lockedBootstrapErrorMessage}`,
      );
    }

    if (lockedBootstrapStatus?.localBootstrapState === "transfer-pending") {
      return renderPreAuthState(
        views.moveHere({
          feedback: vaultActionFeedback,
          isOpening: isRecoveringBootstrap,
          onOpenWithRecoveryPhrase: () => {
            void recoverBootstrap();
          },
        }),
        "move-to-this-mac",
      );
    }


    if (
      !lockedBootstrapStatus?.onboardingComplete &&
      !(
        lockedBootstrapStatus?.localBootstrapState === "onboarding" &&
        lockedBootstrapStatus.unlockKeyAvailable
      )
    ) {
      return renderPreAuthState(
        onboardingScreen,
        `onboarding:${lockedBootstrapStatus?.localBootstrapState ?? "missing"}`,
      );
    }

    return renderPreAuthState(
      views.locked({
        recoveryAvailable:
          lockedBootstrapStatus.recoveryAvailable &&
          runtimeStatus.localStore.state !== "open",
        stillSyncing:
          runtimeStatus.localStore.state === "open" ? stillSyncingLine(runtimeStatus.sync.unsentWork) : null,
        feedback: vaultActionFeedback,
        isRecovering: isRecoveringBootstrap,
        isUnlocking,
        onRecover: () => {
          void recoverBootstrap();
        },
        onUnlock: () => {
          void unlockLockedRuntime();
        },
      }),
      "locked",
      "closed",
    );
  }

  if (runtimeStatus.workspaceGrantRevoked) {
    return renderPreAuthState(
      views.grantRevoked({
        onRetry: () => {
          void runtimeRefreshStatus();
        },
      }),
      "workspace-grant-revoked",
    );
  }

  if (accountIsLoading && !accountStatus) {
    return renderPreAuthState(
      views.opening("Opening your account"),
      "unlocked:account-loading",
      "open",
    );
  }

  if (accountErrorMessage && !accountStatus) {
    return renderPreAuthState(
      views.unavailable({
        description: accountErrorMessage,
        onRetry: () => {
          void accountRefreshStatus();
        },
      }),
      `account-unavailable:${accountErrorMessage}`,
    );
  }

  if (!accountStatus?.onboardingComplete) {
    return renderPreAuthState(
      onboardingScreen,
      `onboarding:${accountStatus?.localBootstrapState ?? "missing"}`,
    );
  }

  if (firstRunStep === "first-space") {
    return renderPreAuthState(
      views.firstSpace({ onFinish: () => finishFirstRunStep("first-space") }),
      "first-run:first-space",
    );
  }

  if (firstRunStep === "notifications") {
    return renderPreAuthState(
      views.notifications
        ? views.notifications({ errorMessage: accountErrorMessage, onFinish: () => finishFirstRunStep("notifications") })
        : accountErrorMessage
          ? views.unavailable({ description: accountErrorMessage, onRetry: () => void askNotificationPermission() })
          : null,
      "first-run:notifications",
    );
  }

  return (
    <>
      <BlossomStage target="open" />
      <Fragment key={runtimeStatus.authorityGeneration}>{children}</Fragment>
      <AppStatusToast />
    </>
  );
};
