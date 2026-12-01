import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { usePlatform } from "../platform/context";
import { discardUnconfirmedYdocSavesForRetractedSpaces } from "../platform/runtime/yjs/opaqueYdocPersistence";
import {
  hostReadModelQueryKeysForSurfaces,
  invalidateHostReadModelQueries,
  supersedeHostReadModelQueries
} from "../app/host-changes/queryInvalidation";

interface HostChanges {
  generation: number;
  retractedAt?: number;
}

export const useHostChanges = (spaceId: string | null): HostChanges => {
  const { appRuntimeAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const [host, setHost] = useState<HostChanges>({ generation: 0 });

  useEffect(() => {
    let disposed = false;
    let stop = () => {};
    void appRuntimeAdapter
      .subscribeUpdated((event) => {
        if (disposed) return;
        const retracted = event.retractedSpaceIds.length > 0;
        if (retracted) discardUnconfirmedYdocSavesForRetractedSpaces(event.retractedSpaceIds);
        const queryKeys = hostReadModelQueryKeysForSurfaces(event.invalidated);
        void (retracted ? supersedeHostReadModelQueries : invalidateHostReadModelQueries)(queryClient, queryKeys);
        setHost((current) => ({
          generation: Math.max(current.generation, event.generation),
          retractedAt:
            spaceId !== null && event.retractedSpaceIds.includes(spaceId)
              ? (current.retractedAt ?? 0) + 1
              : current.retractedAt
        }));
      })
      .then((unsubscribe) => {
        if (disposed) unsubscribe();
        else stop = unsubscribe;
      });
    return () => {
      disposed = true;
      stop();
    };
  }, [appRuntimeAdapter, queryClient, spaceId]);

  return host;
};
