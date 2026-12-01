import type { HomeHubRow as HomeHubRowView } from "../../runtime";

interface HomeHubRowProps {
  row: HomeHubRowView;
}

const toneClassNames: Record<HomeHubRowView["colorTone"], string> = {
  primary: "bg-primary",
  blue: "bg-(--facet-indigo)",
  green: "bg-(--facet-moss)",
  muted: "bg-text-secondary"
};

export const HomeHubRow = ({ row }: HomeHubRowProps) => (
  <div className="flex w-full items-center justify-between gap-md rounded-control border border-border-muted bg-surface text-text">
    <span className="flex items-center gap-xs">
      <span className={`inline-block h-xs w-xs rounded-full ${toneClassNames[row.colorTone]}`} aria-hidden="true" />
      <strong>{row.label}</strong>
    </span>
  </div>
);
