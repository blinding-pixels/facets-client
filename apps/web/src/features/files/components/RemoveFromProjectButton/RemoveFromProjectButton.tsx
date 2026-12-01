import { BusyButton } from "../../../../ui/BusyButton";
interface RemoveFromProjectButtonProps {
  isRemoving: boolean;
  onRemove: () => void;
}

export const RemoveFromProjectButton = ({
  isRemoving,
  onRemove
}: RemoveFromProjectButtonProps) => (
  <BusyButton
    type="button"
    onClick={onRemove}
    busy={isRemoving}
    className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
  >
    {isRemoving ? "Removing…" : "Remove from Project"}
  </BusyButton>
);
