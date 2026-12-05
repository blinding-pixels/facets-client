import type { HomeHubRow as HomeHubRowView } from "../../runtime";

interface HomeHubRowProps {
  onOpen: () => void;
  row: HomeHubRowView;
  status: string | null;
}

const toneClassNames: Record<HomeHubRowView["colorTone"], string> = {
  primary: "bg-primary",
  blue: "bg-(--facet-indigo)",
  green: "bg-(--facet-moss)",
  muted: "bg-text-secondary"
};

export const HomeHubRow = ({ onOpen, row, status }: HomeHubRowProps) => (
  <button
    type="button"
    className="flex min-h-[var(--control-height)] w-full items-center justify-between gap-md rounded-control border border-border-muted bg-surface px-sm py-xs text-left text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
    onClick={onOpen}
  >
    <span className="flex items-center gap-xs">
      <span className={`inline-block h-xs w-xs rounded-full ${toneClassNames[row.colorTone]}`} aria-hidden="true" />
      <strong>{row.label}</strong>
    </span>
    {status ? <span>{status}</span> : null}
  </button>
);
