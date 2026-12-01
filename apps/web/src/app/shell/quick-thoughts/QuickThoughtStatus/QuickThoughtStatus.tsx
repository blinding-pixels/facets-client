interface QuickThoughtStatusProps {
  failureMessage?: string | null;
  statusMessage?: string | null;
}

export const QuickThoughtStatus = ({ failureMessage, statusMessage }: QuickThoughtStatusProps) => (
  <p
    role="status"
    aria-live="polite"
    aria-atomic="true"
    className="m-0 min-h-5 text-label-sm text-text-secondary"
  >
    {failureMessage ?? statusMessage ?? ""}
  </p>
);
