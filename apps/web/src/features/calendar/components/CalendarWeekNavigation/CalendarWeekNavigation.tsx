interface CalendarWeekNavigationProps {
  contextLabel: string;
  weekLabel: string;
  onShiftWeek: (weeks: number) => void;
}

export const CalendarWeekNavigation = ({ contextLabel, weekLabel, onShiftWeek }: CalendarWeekNavigationProps) => (
  <div className="flex items-center justify-between gap-sm">
    <button
      type="button"
      className="min-h-[calc(var(--space-lg)+var(--space-sm))] rounded-control border border-transparent bg-transparent px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
      onClick={() => onShiftWeek(-1)}
      aria-label={`Previous week for ${contextLabel}`}
    >
      Back
    </button>
    <p aria-live="polite">{weekLabel}</p>
    <button
      type="button"
      className="min-h-[calc(var(--space-lg)+var(--space-sm))] rounded-control border border-transparent bg-transparent px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
      onClick={() => onShiftWeek(1)}
      aria-label={`Next week for ${contextLabel}`}
    >
      Next
    </button>
  </div>
);
