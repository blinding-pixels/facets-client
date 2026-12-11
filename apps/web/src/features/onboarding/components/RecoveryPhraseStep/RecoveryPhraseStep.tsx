import { useEffect, useId, useRef, useState } from "react";
import type {
  AccountBootstrapStatusDto,
  RecoveryPhraseFlowResultDto
} from "@facets/contracts";
import { recoveryPhraseFailure } from "../../../../platform/failures";
import { devicePlatform } from "../../../../platform/shell";
import { useFailureReport } from "../../../../ui/error-slip/useFailureReport";
import { BusyButton } from "../../../../ui/BusyButton";

interface RecoveryPhraseStepProps {
  onReveal: () => Promise<RecoveryPhraseFlowResultDto>;
  status: AccountBootstrapStatusDto;
}

export const RecoveryPhraseStep = ({
  onReveal,
  status
}: RecoveryPhraseStepProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);
  const [flowStatus, setFlowStatus] =
    useState<RecoveryPhraseFlowResultDto["status"] | null>(null);
  const reportFailure = useFailureReport();
  const [isStarting, setIsStarting] = useState(false);
  const revealRequestInFlightRef = useRef(false);
  const descriptionId = useId();
  const confirmed = status.recoveryPhrase.state === "confirmed";

  const reportRevealFailure = (reason: RecoveryPhraseFlowResultDto["unavailableReason"]) => {
    reportFailure(recoveryPhraseFailure(reason), {
      retry: { label: "Try again", run: () => void handleReveal() },
    });
  };

  const handleReveal = async () => {
    if (revealRequestInFlightRef.current || confirmed) {
      return;
    }
    revealRequestInFlightRef.current = true;
    setIsStarting(true);
    try {
      const result = await onReveal();
      setFlowStatus(result.status);
      if (result.status === "failed") {
        reportRevealFailure(result.unavailableReason);
      }
    } catch {
      setFlowStatus("failed");
      reportRevealFailure(null);
    } finally {
      revealRequestInFlightRef.current = false;
      setIsStarting(false);
    }
  };

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section
      className="grid gap-md"
      aria-labelledby="recovery-heading"
      aria-describedby={descriptionId}
    >
      <div className="grid gap-xs">
        <h1
          ref={headingRef}
          id="recovery-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          Recovery phrase
        </h1>
        <div id={descriptionId} className="grid gap-xs text-text-secondary">
          <p className="m-0">
            You'll need this phrase to restore Facets on {devicePlatform.newDevice} or from a backup.
          </p>
          <p className="m-0">
            It's shown once, in the next window. It's the only way to open your
            data on {devicePlatform.anotherDevice}, so keep it somewhere safe.
          </p>
        </div>
      </div>

      <BusyButton
        type="button"
        className="button-primary w-fit"
        disabled={confirmed}
        busy={isStarting}
        onClick={() => {
          void handleReveal();
        }}
      >
        {isStarting ? "Showing recovery phrase…" : "Show recovery phrase"}
      </BusyButton>

      {flowStatus === "dismissed" ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status">
          Recovery phrase window dismissed.
        </p>
      ) : null}

      {flowStatus === "confirmed" || confirmed ? (
        <p className="m-0 text-label-sm text-text" role="status">
          Recovery phrase confirmed.
        </p>
      ) : null}
    </section>
  );
};
