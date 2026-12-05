import { useId, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type { FacetsAccountAdapter } from "../../../../platform/account";
import { BusyButton } from "../../../../ui/BusyButton";
import { formatBytes } from "../../../files";
import { accountQueryKeys } from "../../runtime/queryKeys";

interface AccountStorageSectionProps {
  accountAdapter: FacetsAccountAdapter;
}

const percentUsed = (usedBytes: number, limitBytes: number): number =>
  limitBytes > 0 ? Math.min(100, (usedBytes / limitBytes) * 100) : 0;

const percentLabel = (percent: number): string =>
  percent > 0 && percent < 1 ? "Less than 1%" : `${Math.round(percent)}%`;

export const AccountStorageSection = ({ accountAdapter }: AccountStorageSectionProps) => {
  const headingId = useId();
  const [opening, setOpening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const storage = useQuery({
    queryKey: accountQueryKeys.storage,
    queryFn: () => accountAdapter.queryStorage(),
  });
  const shown = storage.data?.available ? storage.data : null;
  const percent = shown ? percentUsed(shown.usedBytes, shown.limitBytes) : 0;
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
      {shown ? (
        <div className="grid gap-2xs">
          <progress
            aria-label="Storage used"
            aria-valuetext={`${percentLabel(percent)} used`}
            className="h-2xs w-full appearance-none overflow-hidden rounded-full bg-border-muted [&::-webkit-progress-bar]:bg-border-muted [&::-webkit-progress-value]:rounded-full [&::-webkit-progress-value]:bg-primary"
            max={100}
            value={percent}
          />
          <p className="m-0 flex justify-between gap-xs text-label-sm text-text-secondary">
            <span>
              {formatBytes(shown.usedBytes)} of {formatBytes(shown.limitBytes)}
            </span>
            <span>{percentLabel(percent)}</span>
          </p>
        </div>
      ) : (
        <p className="m-0 text-label-sm text-text-secondary">
          Your storage shows here once Facets reaches the internet.
        </p>
      )}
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
