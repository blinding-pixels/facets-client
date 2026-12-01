import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";

interface QuickThoughtsButtonProps {
  controlsId?: string;
  expanded?: boolean;
  onClick?: () => void;
}

export const QuickThoughtsButton = ({ controlsId, expanded = false, onClick }: QuickThoughtsButtonProps) => (
  <button
    type="button"
    aria-controls={controlsId}
    aria-expanded={expanded}
    aria-haspopup="dialog"
    aria-label="Quick thoughts"
    data-shell-quick-thoughts-trigger="true"
    className="inline-flex min-h-[var(--control-height)] items-center gap-2xs rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
    onClick={onClick}
  >
    <FacetsIcon name="thought" />
    <span>Quick thoughts</span>
  </button>
);
