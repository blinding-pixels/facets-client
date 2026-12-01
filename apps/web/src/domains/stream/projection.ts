import type {
  HomeStreamItemView,
  StreamKind,
  StreamProjection,
  StreamRecord,
  StreamScope,
  StreamSortMode,
  StreamTypeFilter
} from "./types";

const kindLabels: Record<StreamKind, string> = {
  task: "Task",
  event: "Event",
  thought: "Thought",
  activity: "Activity"
};

export const projectStreamItem = (item: StreamRecord): HomeStreamItemView => {
  const sourceLabel = item.sourceLabel ?? item.projectName ?? item.spaceName ?? "Home";
  const dueLabel = item.dueAtText?.trim() || null;

  return {
    id: item.id,
    title: item.title,
    body: item.body?.trim() || null,
    kind: item.kind,
    kindLabel: kindLabels[item.kind],
    sourceLabel,
    createdAtLabel: item.createdAtText,
    updatedAtLabel: item.updatedAtText,
    dueLabel,
    timestampLabel: dueLabel ? `Due ${dueLabel}` : `Updated ${item.updatedAtText}`,
    isUnseen: item.seen === false
  };
};

export const projectStream = (
  items: StreamRecord[],
  options: {
    filter: StreamTypeFilter;
    scope: StreamScope;
    sortMode: StreamSortMode;
    spaceId?: string | null;
  }
): StreamProjection => {
  const projectedItems = items
    .filter((item) => options.scope === "all" || item.relevance === "relevant")
    .filter((item) => matchesFilter(item, options.filter))
    .filter((item) => !options.spaceId || item.spaceId === options.spaceId)
    .sort((left, right) => sortStreamRecords(left, right, options.sortMode))
    .map(projectStreamItem);

  return {
    scope: options.scope,
    filter: options.filter,
    sortMode: options.sortMode,
    items: projectedItems,
    totalItems: projectedItems.length,
    unseenItems: projectedItems.filter((item) => item.isUnseen).length
  };
};

const matchesFilter = (item: StreamRecord, filter: StreamTypeFilter): boolean => {
  if (filter === "tasks") {
    return item.kind === "task";
  }

  if (filter === "events") {
    return item.kind === "event";
  }

  return true;
};

const sortStreamRecords = (left: StreamRecord, right: StreamRecord, sortMode: StreamSortMode): number => {
  if (sortMode === "updated") {
    return compareDesc(left.updatedSortKey, right.updatedSortKey) || compareTitle(left, right);
  }

  return (
    compareNullableAsc(left.dueSortKey ?? null, right.dueSortKey ?? null)
    || compareDesc(left.updatedSortKey, right.updatedSortKey)
    || compareTitle(left, right)
  );
};

const compareNullableAsc = (left: string | null, right: string | null): number => {
  if (left && right) {
    return left.localeCompare(right);
  }

  if (left) {
    return -1;
  }

  if (right) {
    return 1;
  }

  return 0;
};

const compareDesc = (left: string, right: string): number => right.localeCompare(left);

const compareTitle = (left: StreamRecord, right: StreamRecord): number =>
  left.title.localeCompare(right.title) || left.id.localeCompare(right.id);
