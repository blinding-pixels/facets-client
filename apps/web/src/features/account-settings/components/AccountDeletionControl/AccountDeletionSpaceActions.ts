import type { ShellSpaceItem } from "@facets/contracts";

export interface AccountDeletionSpaceActions {
  spaces: readonly ShellSpaceItem[];
  onDeleteSpace?: (space: ShellSpaceItem, invoker?: HTMLElement | null) => void;
}
