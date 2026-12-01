import { useEffect, useId, useRef, useState } from "react";
import type {
  AccountBootstrapStatusDto,
  SaveProfileRegistrationIntentRequestDto
} from "@facets/contracts";
import { ProfileAvatarVisual } from "../../../../ui/ProfileAvatarVisual";
import { BusyButton } from "../../../../ui/BusyButton";

interface ProfileRegistrationStepProps {
  description?: string;
  heading?: string;
  initialRequest?: SaveProfileRegistrationIntentRequestDto | null;
  onSubmit: (request: SaveProfileRegistrationIntentRequestDto) => void | Promise<void>;
  submitLabel?: string;
  status: AccountBootstrapStatusDto;
}

export const ProfileRegistrationStep = ({
  description = "Name this local profile.",
  heading = "What's your name?",
  initialRequest = null,
  onSubmit,
  submitLabel = "Save local profile",
  status
}: ProfileRegistrationStepProps) => {
  const headingRef = useRef<HTMLHeadingElement | null>(null);
  const descriptionId = useId();
  const localOnlyNoteId = useId();
  const submitHelpId = useId();
  const existingProfile = initialRequest?.profile ?? status.profile;
  const [firstName, setFirstName] = useState(existingProfile?.firstName ?? "");
  const [lastName, setLastName] = useState(existingProfile?.lastName ?? "");
  const [email, setEmail] = useState(existingProfile?.email ?? "");
  const submitInFlightRef = useRef(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const displayName = [firstName.trim(), lastName.trim()]
    .filter(Boolean)
    .join(" ") || "Your Facets";
  const initials = `${firstName.trim().charAt(0)}${lastName.trim().charAt(0)}`
    .toUpperCase() || "F";

  const canSubmit =
    firstName.trim().length > 0 && lastName.trim().length > 0;

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section
      className="grid gap-md"
      aria-labelledby="profile-registration-heading"
      aria-describedby={descriptionId}
    >
      <div className="grid gap-xs">
        <h1
          ref={headingRef}
          id="profile-registration-heading"
          className="m-0 font-serif text-heading-1 focus:outline-none"
          tabIndex={-1}
        >
          {heading}
        </h1>
        <p id={descriptionId} className="m-0 text-text-secondary">
          {description}
        </p>
        <p id={localOnlyNoteId} className="m-0 text-label-sm text-text-secondary">
          Email is optional.
        </p>
      </div>

      <div className="cluster items-center gap-sm">
        <ProfileAvatarVisual
          dataUrl={status.avatar.previewDataUrl}
          displayName={displayName}
          initials={initials}
          sizeClassName="h-[4rem] w-[4rem] text-title-sm"
        />
        <p className="m-0 text-label-sm text-text-secondary">
          You can choose or crop a profile picture from the profile menu after
          setup.
        </p>
      </div>

      <form
        className="grid gap-md"
        aria-busy={isSubmitting}
        onSubmit={async (event) => {
          event.preventDefault();
          if (!canSubmit || submitInFlightRef.current) {
            return;
          }
          submitInFlightRef.current = true;
          setIsSubmitting(true);
          const trimmedEmail = email.trim();
          try {
            await onSubmit({
              profile: {
                firstName: firstName.trim(),
                lastName: lastName.trim(),
                ...(trimmedEmail.length > 0 ? { email: trimmedEmail } : {})
              }
            });
          } finally {
            submitInFlightRef.current = false;
            setIsSubmitting(false);
          }
        }}
      >
        <div className="grid gap-sm [grid-template-columns:repeat(auto-fit,minmax(14rem,1fr))]">
          <label className="grid gap-2">
            <span>First name</span>
            <input
              type="text"
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              value={firstName}
              autoComplete="given-name"
              aria-required="true"
              onChange={(event) => setFirstName(event.target.value)}
            />
          </label>

          <label className="grid gap-2">
            <span>Last name</span>
            <input
              type="text"
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              value={lastName}
              autoComplete="family-name"
              aria-required="true"
              onChange={(event) => setLastName(event.target.value)}
            />
          </label>

          <label className="grid gap-2">
            <span>Email <span className="text-text-secondary">(optional)</span></span>
            <input
              type="email"
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
              value={email}
              autoComplete="email"
              aria-describedby={localOnlyNoteId}
              onChange={(event) => setEmail(event.target.value)}
            />
          </label>
        </div>

        <p
          id={submitHelpId}
          className={`m-0 text-label-sm ${canSubmit ? "sr-only" : "text-text-secondary"}`}
          role="status"
        >
          {canSubmit ? "" : "First and last name are required."}
        </p>

        <BusyButton
          type="submit"
          className="button-primary w-fit"
          disabled={!canSubmit}
          busy={isSubmitting}
          aria-describedby={submitHelpId}
        >
          {submitLabel}
        </BusyButton>
      </form>
    </section>
  );
};
