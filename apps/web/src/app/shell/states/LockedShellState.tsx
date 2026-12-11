import { useEffect } from "react";
import { markLockedScreen } from "../../../platform/observability/performanceMeasurements";
import { devicePlatform } from "../../../platform/shell";
import { ShellStateFrame } from "./ShellStateFrame";
import { BusyButton } from "../../../ui/BusyButton";

interface LockedShellStateProps {
  feedback?: { message: string } | null;
  isRecovering?: boolean;
  isUnlocking?: boolean;
  onRecover: () => void;
  onUnlock: () => void;
  recoveryAvailable?: boolean;
  stillSyncing?: string | null;
}

export const LockedShellState = ({
  feedback = null,
  isRecovering = false,
  isUnlocking = false,
  onRecover,
  onUnlock,
  recoveryAvailable = true,
  stillSyncing = null,
}: LockedShellStateProps) => {
  useEffect(markLockedScreen);
  return (
    <ShellStateFrame
      heading="Facets is locked"
      actions={
        <div className="grid gap-xs">
          <div className="flex flex-wrap gap-xs">
            <BusyButton
              type="button"
              data-route-focus-target="true"
              className="button-primary"
              busy={isUnlocking || isRecovering}
              aria-busy={isUnlocking || isRecovering}
              aria-describedby="unlock-hint"
              onClick={onUnlock}
            >
              {isUnlocking ? "Unlocking Facets…" : "Unlock Facets"}
            </BusyButton>
            {recoveryAvailable ? (
              <BusyButton
                type="button"
                className="button-secondary"
                busy={isUnlocking || isRecovering}
                aria-busy={isUnlocking || isRecovering}
                onClick={onRecover}
              >
                {isRecovering ? "Restoring…" : "Use recovery phrase"}
              </BusyButton>
            ) : null}
          </div>
          <span id="unlock-hint" hidden>Uses {devicePlatform.unlockMethod}.</span>
          {stillSyncing ? <p className="m-0 text-body-sm text-text-secondary">{stillSyncing}</p> : null}
          <p
            className={`m-0 text-label-sm ${feedback ? "text-text-secondary" : "sr-only"}`}
            role="status"
            aria-live="polite"
          >
            {feedback?.message ?? ""}
          </p>
        </div>
      }
    />
  );
};
