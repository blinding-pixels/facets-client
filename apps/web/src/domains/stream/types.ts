export type StreamKind = "task" | "event" | "reminder" | "notification";
export type StreamScope = "relevant" | "all";
export type StreamSortMode = "due" | "updated";
export type StreamTypeFilter = "all" | "tasks" | "events" | "reminders";

export interface StreamRecord {
  id: string;
  title: string;
  body?: string | null;
  kind: StreamKind;
  sourceLabel?: string | null;
  whenText: string | null;
  dueSortKey?: string | null;
  updatedSortKey: string;
  spaceId?: string | null;
  spaceName?: string | null;
  projectId?: string | null;
  projectName?: string | null;
  seen?: boolean;
  done?: boolean;
  relevance: StreamScope;
}

export interface HomeStreamItemView {
  id: string;
  title: string;
  body: string | null;
  kind: StreamKind;
  kindLabel: string;
  sourceLabel: string | null;
  timestampLabel: string;
  isUnseen: boolean;
  isDone: boolean;
}

export interface StreamProjection {
  scope: StreamScope;
  filter: StreamTypeFilter;
  sortMode: StreamSortMode;
  items: HomeStreamItemView[];
  totalItems: number;
  unseenItems: number;
}
