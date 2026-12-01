import { useMemo, useState } from "react";
import {
  projectStream,
  type StreamProjection,
  type StreamRecord,
  type StreamSortMode,
  type StreamTypeFilter
} from "../../domains/stream";

export interface StreamViewModel {
  projection: StreamProjection;
  filter: StreamTypeFilter;
  sortMode: StreamSortMode;
  spaceId: string | null;
  setFilter: (filter: StreamTypeFilter) => void;
  setSortMode: (sortMode: StreamSortMode) => void;
  setSpaceId: (spaceId: string | null) => void;
}

export const useStream = (records: StreamRecord[]): StreamViewModel => {
  const [filter, setFilter] = useState<StreamTypeFilter>("all");
  const [sortMode, setSortMode] = useState<StreamSortMode>("due");
  const [spaceId, setSpaceId] = useState<string | null>(null);

  const projection = useMemo(
    () =>
      projectStream(records, {
        filter,
        scope: "relevant",
        sortMode,
        spaceId
      }),
    [filter, records, sortMode, spaceId]
  );

  return {
    projection,
    filter,
    sortMode,
    spaceId,
    setFilter,
    setSortMode,
    setSpaceId
  };
};
