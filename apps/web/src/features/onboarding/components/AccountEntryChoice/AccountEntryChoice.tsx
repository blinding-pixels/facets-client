import { useEffect, useRef } from "react";
import { BusyButton } from "../../../../ui/BusyButton";
import { LegalLink } from "../../../../ui/LegalLink";

export interface AccountRecoveryChoice {
  feedback: { message: string } | null;
  isRecovering: boolean;
  onRecover: () => void;
}

interface AccountEntryChoiceProps {
  onBeginSetup: () => void;
  onLinkThisDevice?: () => void;
  recovery?: AccountRecoveryChoice;
}

export const AccountEntryChoice = ({
  onBeginSetup,
  onLinkThisDevice,
  recovery,
}: AccountEntryChoiceProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section
      className="grid gap-md"
      aria-labelledby="onboarding-start-heading"
    >
      <div className="grid gap-sm">
        <h1
          ref={headingRef}
          id="onboarding-start-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          Welcome to Facets.
        </h1>
      </div>
      <button
        type="button"
        className="button-primary w-fit"
        onClick={onBeginSetup}
      >
        Start setup
      </button>
      {onLinkThisDevice ? (
        <button type="button" className="button-secondary w-fit" onClick={onLinkThisDevice}>
          I already use Facets on another device
        </button>
      ) : null}
      {recovery ? (
        <>
          <BusyButton
            type="button"
            className="button-secondary w-fit"
            busy={recovery.isRecovering}
            aria-busy={recovery.isRecovering}
            aria-describedby="onboarding-recovery-hint"
            onClick={recovery.onRecover}
          >
            {recovery.isRecovering ? "Opening your account…" : "Use my recovery phrase"}
          </BusyButton>
          <p id="onboarding-recovery-hint" className="m-0 text-label-sm text-text-secondary">
            For when you no longer have your other device. Sign in to Facets in the browser, then enter your twelve words.
          </p>
          <p
            className={`m-0 text-label-sm ${recovery.feedback ? "text-text-secondary" : "sr-only"}`}
            role="status"
            aria-live="polite"
          >
            {recovery.feedback?.message ?? ""}
          </p>
        </>
      ) : null}
      <p className="m-0 text-label-sm text-text-secondary">
        By using Facets, you agree to our{" "}
        <LegalLink page="terms">Terms of Service</LegalLink> and{" "}
        <LegalLink page="privacy">Privacy Policy</LegalLink>.
      </p>
    </section>
  );
};
