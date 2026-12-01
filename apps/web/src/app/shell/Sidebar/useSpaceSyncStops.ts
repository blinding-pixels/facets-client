import { useEffect, useRef, useState } from "react";
import { useRuntimeStatus } from "../../providers/RuntimeStatusProvider";
import { isSyncHistoryStopReason, syncHistoryStopFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import type { ShellSpaceItem } from "../types";

export type SpaceSyncNotes = Readonly<Record<string, string>>;

const sameNotes = (left: SpaceSyncNotes, right: SpaceSyncNotes): boolean => {
  const leftKeys = Object.keys(left);
  return leftKeys.length === Object.keys(right).length && leftKeys.every((key) => left[key] === right[key]);
};

export const useSpaceSyncStops = (spaces: ShellSpaceItem[]): SpaceSyncNotes => {
  const { runtimeStatus } = useRuntimeStatus();
  const report = useFailureReport("action");
  const slipped = useRef(new Set<string>());
  const [notes, setNotes] = useState<SpaceSyncNotes>({});
  const waits = runtimeStatus?.sync.waits;

  useEffect(() => {
    const next: Record<string, string> = {};
    const stopped = new Set<string>();
    for (const space of spaces) {
      const reason = waits?.find((wait) => wait.spaceId === space.id && isSyncHistoryStopReason(wait.class))?.class;
      if (!reason || !isSyncHistoryStopReason(reason)) {
        continue;
      }
      const stop = `${space.id}:${reason}`;
      stopped.add(stop);
      const failure = syncHistoryStopFailure(reason, space.name);
      if (failure.disposition !== "wait" && slipped.current.has(stop)) {
        continue;
      }
      const words = report(failure);
      if (words) {
        next[space.id] = words;
      } else {
        slipped.current.add(stop);
      }
    }
    for (const stop of slipped.current) {
      if (!stopped.has(stop)) {
        slipped.current.delete(stop);
      }
    }
    setNotes((current) => (sameNotes(current, next) ? current : next));
  }, [report, spaces, waits]);

  return notes;
};
