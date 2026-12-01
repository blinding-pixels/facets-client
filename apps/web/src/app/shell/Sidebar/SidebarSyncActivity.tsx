import { useEffect, useState } from "react";
import { backgroundUnavailableFailure, unreasonedFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import { useRuntimeStatus } from "../../providers/RuntimeStatusProvider";
import { useQuery } from "@tanstack/react-query";
import type { SyncActivityItemDto } from "@facets/contracts";
import { usePlatform } from "../../../platform/context";
import { syncActivityQueryKey } from "../../../platform/runtime";

const countedLabel = (count: number, one: string, many: string) =>
  count === 1 ? one : many.replace("{count}", String(count));

export const syncActivityItemLabel = (item: SyncActivityItemDto): string => {
  switch (item.kind) {
    case "changes":
      return countedLabel(item.count, "Sending 1 change", "Sending {count} changes");
    case "invite":
      return item.email ? `Invite to ${item.email}` : "Sending an invite response";
    case "inviteAwaitingRecipient":
      return `Invite to ${item.email} · waiting for them to join`;
    case "membershipSteps":
      return countedLabel(item.count, "Updating Space members", "Updating Space members ({count} steps)");
    case "upload":
      return item.percent === null ? `Uploading ${item.name}` : `Uploading ${item.name}, ${item.percent}%`;
    case "spaceSend":
      return `Sending this Space to ${item.recipient ?? "a new member"}, ${item.percent}%`;
    case "spaceSendRefused":
      return `Couldn't send this Space to ${item.recipient ?? "a new member"}: it's larger than the relay accepts`;
  }
};

export const SidebarSyncActivityList = ({ listId, open }: { listId: string; open: boolean }) => {
  const { runtimeAdapter } = usePlatform();
  const { unlock } = useRuntimeStatus();
  const activity = useQuery({
    queryKey: syncActivityQueryKey,
    queryFn: () => runtimeAdapter.getSyncActivity(),
    enabled: open,
  });
  const report = useFailureReport("background");
  const [statusWords, setStatusWords] = useState<string | null>(null);
  const reason = activity.data?.unavailableReason;
  const { isError, refetch } = activity;
  useEffect(() => {
    const failure = isError
      ? unreasonedFailure("Facets couldn't list what's syncing.")
      : reason ? backgroundUnavailableFailure(reason) : null;
    setStatusWords(open && failure ? report(failure, {
      retry: { label: "Try again", run: () => void refetch() },
      unlock: { label: "Unlock", run: () => void unlock() },
    }) : null);
  }, [isError, open, reason, refetch, report, unlock]);
  const items = activity.data?.items ?? [];
  const unavailable = activity.isError || Boolean(activity.data?.unavailableReason);

  if (!open) {
    return null;
  }
  if (unavailable) {
    return (
      <p id={listId} role="status" className="m-0 px-xs text-body-sm text-text">
        {statusWords}
      </p>
    );
  }
  if (activity.data && items.length === 0) {
    return (
      <p id={listId} className="m-0 px-xs text-body-sm text-text">
        Nothing is waiting to send.
      </p>
    );
  }
  if (items.length === 0) {
    return null;
  }
  return (
    <ul id={listId} aria-label="Sync activity details" className="m-0 grid list-none gap-2xs px-xs text-body-sm text-text">
      {items.map((item, index) => (
        <li key={`${item.kind}-${index}`}>{syncActivityItemLabel(item)}</li>
      ))}
    </ul>
  );
};
