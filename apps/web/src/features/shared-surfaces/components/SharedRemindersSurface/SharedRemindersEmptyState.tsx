interface SharedRemindersEmptyStateProps {
  label: string;
}

export const SharedRemindersEmptyState = ({ label }: SharedRemindersEmptyStateProps) => (
  <div className="grid gap-2xs rounded-panel border border-dashed border-border-muted bg-surface-low p-md text-text-secondary" role="status" aria-live="polite">
    <p className="m-0 font-semibold text-text">Nothing here.</p>
    <p className="m-0">{label}</p>
  </div>
);
