import { ShellStateFrame } from "./ShellStateFrame";

interface UnavailableShellStateProps {
  description: string;
  onRetry: () => void;
}

export const UnavailableShellState = ({ description, onRetry }: UnavailableShellStateProps) => (
  <ShellStateFrame
    heading="Facets is unavailable"
    description={description}
    actions={(
      <button type="button" className="button-secondary" onClick={onRetry}>
        Retry
      </button>
    )}
  />
);
