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
  reminder: "Reminder",
  notification: "Notification"
};

export const projectStreamItem = (item: StreamRecord): HomeStreamItemView => {
  const sourceLabel = item.sourceLabel ?? item.projectName ?? item.spaceName ?? null;
  const when = item.whenText?.trim() || null;

  return {
    id: item.id,
    title: item.title,
    body: item.body?.trim() || null,
    kind: item.kind,
    kindLabel: kindLabels[item.kind],
    sourceLabel,
    timestampLabel: item.kind === "task" ? (when ? `Due ${when}` : "No due date") : (when ?? ""),
    isUnseen: item.seen === false,
    isDone: item.done === true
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

const filterKinds: Record<StreamTypeFilter, StreamKind | null> = { all: null, tasks: "task", events: "event", reminders: "reminder" };

const matchesFilter = (item: StreamRecord, filter: StreamTypeFilter): boolean =>
  filterKinds[filter] === null || item.kind === filterKinds[filter];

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
