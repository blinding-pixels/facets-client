import { useEffect, useRef } from "react";
import { devicePlatform } from "../../../../platform/shell";
import { BusyButton } from "../../../../ui/BusyButton";

interface UnlockKeyStepProps {
  onComplete: () => void;
  isCreating?: boolean;
}

export const UnlockKeyStep = ({
  isCreating = false,
  onComplete
}: UnlockKeyStepProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section className="grid gap-md" aria-labelledby="onboarding-unlock-key-heading">
      <div className="grid gap-xs">
        <h1
          ref={headingRef}
          id="onboarding-unlock-key-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          Unlock on {devicePlatform.thisDevice}
        </h1>
        <p className="m-0 text-text-secondary">
          Facets opens with {devicePlatform.unlockMethodDetail}. The key stays on {devicePlatform.thisDevice}, so a copy of your data can't be opened anywhere else.
        </p>
      </div>
      <BusyButton
        type="button"
        className="button-primary w-fit"
        busy={isCreating}
        aria-busy={isCreating}
        onClick={onComplete}
      >
        {isCreating ? "Setting up…" : "Turn on unlock"}
      </BusyButton>
    </section>
  );
};
