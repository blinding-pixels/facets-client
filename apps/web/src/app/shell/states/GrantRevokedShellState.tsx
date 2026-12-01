import { ShellStateFrame } from "./ShellStateFrame";

interface GrantRevokedShellStateProps {
  onRetry: () => void;
}

export const GrantRevokedShellState = ({ onRetry }: GrantRevokedShellStateProps) => (
  <ShellStateFrame
    heading="Space access was revoked"
    description="Your access to this Space was revoked, so Facets keeps your data closed to its shared features. You can keep working locally on this device, or ask the Space owner to restore access."
    actions={(
      <button type="button" className="button-secondary" onClick={onRetry}>
        Check access again
      </button>
    )}
  />
);
