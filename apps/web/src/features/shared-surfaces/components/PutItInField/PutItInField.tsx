import type { SharedSurfaceTargetOption } from "../../types";

export const NO_SPACE_TO_ADD_TO = "You don't have a Space you can add to yet.";

interface PutItInFieldProps {
  targets: ReadonlyArray<SharedSurfaceTargetOption>;
  value: string;
  onChange: (targetId: string) => void;
}

export const PutItInField = ({ targets, value, onChange }: PutItInFieldProps) =>
  targets.length === 0 ? (
    <p className="m-0 self-end text-label-sm text-text-secondary">{NO_SPACE_TO_ADD_TO}</p>
  ) : (
    <label className="grid gap-2xs text-label-sm font-semibold text-text">
      Put it in
      <select
        className="min-w-0 rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text"
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        {targets.map((target) => (
          <option key={target.id} value={target.id}>
            {target.label}
          </option>
        ))}
      </select>
    </label>
  );
