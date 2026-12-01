import { ShellStateFrame } from "./ShellStateFrame";

interface DeferredRouteStateProps {
  actionLabel?: string;
  description?: string;
  heading: string;
  onReturnHome?: () => void;
}

export const DeferredRouteState = ({
  actionLabel = "Return to Home",
  description,
  heading,
  onReturnHome
}: DeferredRouteStateProps) => (
  <ShellStateFrame
    heading={heading}
    description={description}
    actions={
      onReturnHome ? (
        <button type="button" className="button-secondary" onClick={onReturnHome}>
          {actionLabel}
        </button>
      ) : undefined
    }
  />
);
