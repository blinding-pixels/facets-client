import { useId, useState } from "react";
import type { FacetsAccountAdapter } from "../../../../platform/account";
import { BusyButton } from "../../../../ui/BusyButton";

interface AccountStorageSectionProps {
  accountAdapter: FacetsAccountAdapter;
}

export const AccountStorageSection = ({ accountAdapter }: AccountStorageSectionProps) => {
  const headingId = useId();
  const [opening, setOpening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const getMoreStorage = async () => {
    setOpening(true);
    setMessage(null);
    try {
      const opened = await accountAdapter.openBilling({ page: "personal-storage" });
      setMessage(
        opened.status === "opened"
          ? "Finish the purchase in your browser. Files waiting for room upload by themselves once it's done."
          : "That didn't finish. Try again.",
      );
    } finally {
      setOpening(false);
    }
  };

  return (
    <section className="grid gap-xs" aria-labelledby={headingId}>
      <h3
        id={headingId}
        className="m-0 text-label-sm font-bold uppercase tracking-wide text-text-secondary"
      >
        Storage
      </h3>
      <p className="m-0 text-label-sm text-text-secondary">
        Your account comes with 2 GB for files. Add 1 TB for $9.99 a month or 2 TB for $15.99 a month.
      </p>
      <BusyButton
        type="button"
        busy={opening}
        disabled={opening}
        className="w-fit rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        onClick={() => void getMoreStorage()}
      >
        Get more storage
      </BusyButton>
      <p
        className={`m-0 text-label-sm text-text-secondary ${message ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {message ?? ""}
      </p>
    </section>
  );
};
