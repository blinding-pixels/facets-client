import { ShellStateFrame } from "./ShellStateFrame";

interface NotFoundShellStateProps {
  onReturnHome: () => void;
}

export const NotFoundShellState = ({ onReturnHome }: NotFoundShellStateProps) => (
  <ShellStateFrame
    heading="Not found"
    description="This item doesn't exist anymore."
    actions={(
      <button type="button" className="button-secondary" onClick={onReturnHome}>
        Go to Home
      </button>
    )}
  />
);
