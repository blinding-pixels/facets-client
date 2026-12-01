interface CalendarEmptyStateProps {
  dayLabel: string;
}

export const CalendarEmptyState = ({ dayLabel }: CalendarEmptyStateProps) => (
  <p className="text-label-sm text-text-secondary">No events for {dayLabel}. Try another day or switch the scope.</p>
);
