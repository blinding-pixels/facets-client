/* eslint-disable jsx-a11y/no-noninteractive-tabindex -- The scrollable legal document must accept keyboard focus. */
import { useId, useRef } from "react";
import { LegalLink } from "../../ui/LegalLink";
import { ModalDialog } from "../../ui/ModalDialog";
import thirdPartyNotices from "../../../../../THIRD_PARTY_NOTICES.md?raw";

interface LegalNoticesDialogProps {
  onClose: () => void;
}

export const LegalNoticesDialog = ({ onClose }: LegalNoticesDialogProps) => {
  const headingId = useId();
  const descriptionId = useId();
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);

  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      initialFocusRef={closeButtonRef}
      onDismiss={onClose}
      restoreFocusOnClose
      size="wide"
    >
        <header className="flex items-start justify-between gap-md">
          <div className="grid gap-2xs">
            <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
              About Facets and open-source licenses
            </h2>
            <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
              Copyright and attribution notices for Facets, its fonts, JavaScript packages, and Rust crates.
            </p>
          </div>
          <button
            ref={closeButtonRef}
            type="button"
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            onClick={onClose}
          >
            Close
          </button>
        </header>
        <nav aria-label="Facets legal policies" className="flex flex-wrap gap-md text-body-sm">
          <LegalLink page="privacy">Privacy Policy</LegalLink>
          <LegalLink page="terms">Terms of Service</LegalLink>
          <LegalLink page="refunds">Refund and Withdrawal Policy</LegalLink>
        </nav>
        <pre
          aria-label="Facets third-party notices"
          tabIndex={0}
          className="m-0 max-h-[calc(100vh-var(--space-2xl)-var(--space-xl))] overflow-auto whitespace-pre-wrap rounded-control border border-border-muted bg-surface-low p-md font-mono text-label-sm leading-relaxed text-text"
        >
          {thirdPartyNotices}
        </pre>
    </ModalDialog>
  );
};
