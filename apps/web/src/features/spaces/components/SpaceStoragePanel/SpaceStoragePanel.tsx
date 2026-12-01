import { useId } from "react";
import { useQuery } from "@tanstack/react-query";
import { formatDisplayDateTime } from "../../../../domains/date-time";
import { usePlatform } from "../../../../platform/context";
import { formatBytes } from "../../../files";
import { spacesQueryKeys } from "../../runtime/queryKeys";

interface SpaceStoragePanelProps {
  shown: boolean;
  spaceId: string;
}

export const SpaceStoragePanel = ({ shown, spaceId }: SpaceStoragePanelProps) => {
  const { spacesAdapter } = usePlatform();
  const headingId = `space-storage-heading-${useId().replace(/:/g, "")}`;
  const { data, isError } = useQuery({
    enabled: shown,
    queryKey: spacesQueryKeys.storage(spaceId),
    queryFn: () => spacesAdapter.queryStorage({ spaceId })
  });
  const summary = isError ? null : (data?.summary ?? null);

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface-container p-md shadow-soft-subtle"
      aria-labelledby={headingId}
    >
      <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
        Storage
      </h2>
      {summary ? (
        <dl className="mt-sm grid grid-cols-[auto_1fr] gap-x-md gap-y-2xs text-body-sm">
          <dt className="text-text-secondary">Files in this Space</dt>
          <dd className="m-0 text-text">{formatBytes(summary.filesBytes)}</dd>
          {summary.usedBytes !== null && summary.limitBytes !== null ? (
            <>
              <dt className="text-text-secondary">
                {summary.pool === "account" ? "Your storage, across your free Spaces" : "This Space's storage"}
              </dt>
              <dd className="m-0 text-text">
                {formatBytes(summary.usedBytes)} of {formatBytes(summary.limitBytes)} used
              </dd>
            </>
          ) : null}
          <dt className="text-text-secondary">As of</dt>
          <dd className="m-0 text-text">
            {formatDisplayDateTime(new Date(summary.observedAtUnixMs), {
              month: "short",
              day: "numeric",
              hour: "numeric",
              minute: "2-digit"
            })}
          </dd>
        </dl>
      ) : (
        <p className="mt-sm mb-0 text-body-sm text-text-secondary" role="status">
          {isError
            ? "Storage usage isn't available right now."
            : data?.unavailableReason === "not-seen-yet"
              ? "Storage appears here once Facets reaches the internet."
              : ""}
        </p>
      )}
    </section>
  );
};
