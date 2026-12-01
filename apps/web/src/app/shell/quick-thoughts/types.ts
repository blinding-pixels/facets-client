export interface QuickThought {
  id: string;
  text: string;
  createdAtText: string;
  pinned?: boolean;
  dismissed?: boolean;
}

export interface QuickThoughtsViewModel {
  thoughts: QuickThought[];
  visibleThoughts: QuickThought[];
  addThought: (text: string) => void;
  dismissThought: (thoughtId: string) => void;
}
