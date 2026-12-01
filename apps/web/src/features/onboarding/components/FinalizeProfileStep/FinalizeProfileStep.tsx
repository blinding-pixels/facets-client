import type { SaveProfileRegistrationIntentRequestDto } from "@facets/contracts";
import { useEffect, useRef } from "react";
import { BusyButton } from "../../../../ui/BusyButton";

interface FinalizeProfileStepProps {
  draft: SaveProfileRegistrationIntentRequestDto;
  isFinishing?: boolean;
  isOpeningSync?: boolean;
  onEnableSync: () => void;
  onFinishLocalOnly: () => void;
  syncMessage?: string | null;
}

export const FinalizeProfileStep = ({
  draft,
  isFinishing = false,
  isOpeningSync = false,
  onEnableSync,
  onFinishLocalOnly,
  syncMessage
}: FinalizeProfileStepProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section className="grid gap-md" aria-labelledby="onboarding-finalize-heading">
      <div className="grid gap-xs">
        <h1
          ref={headingRef}
          id="onboarding-finalize-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          Ready
        </h1>
        <div className="grid max-w-3xl gap-xs text-text-secondary">
          <p className="m-0">
            You're set up. Sync is optional.
          </p>
          <p className="m-0">
            To work with other people, turn on sync now or later from your
            profile menu.
          </p>
          <p className="m-0">
            Thank you for giving Facets a try. I hope this app is useful to you.
            If you find any problems or want to request any features, please
            feel free to reach out.
          </p>
          <p className="m-0 text-text">Eshaan, creator of Facets.</p>
        </div>
      </div>

      <dl className="grid gap-sm rounded-control border border-border-muted bg-surface-container px-sm py-sm [grid-template-columns:repeat(auto-fit,minmax(12rem,1fr))]">
        <div className="grid gap-1">
          <dt className="text-label-sm text-text-secondary">Name</dt>
          <dd className="m-0">{draft.profile.firstName} {draft.profile.lastName}</dd>
        </div>
        <div className="grid gap-1">
          <dt className="text-label-sm text-text-secondary">Email</dt>
          <dd className="m-0">{draft.profile.email || "Not added"}</dd>
        </div>
      </dl>

      <div className="flex flex-wrap gap-xs">
        <BusyButton
          type="button"
          className="button-primary"
          busy={isFinishing}
          onClick={onFinishLocalOnly}
        >
          Enter Facets
        </BusyButton>
        <BusyButton
          type="button"
          className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:opacity-60"
          busy={isFinishing}
          onClick={onEnableSync}
        >
          {isOpeningSync ? "Opening your browser…" : "Turn on sync"}
        </BusyButton>
      </div>
      <p
        className={`m-0 text-label-sm text-text-secondary ${syncMessage ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {syncMessage ?? ""}
      </p>
    </section>
  );
};
