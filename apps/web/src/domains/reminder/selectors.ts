export const recurrenceLabel = (recurrence: unknown): string | null => {
  if (
    typeof recurrence !== "object" ||
    recurrence === null ||
    Array.isArray(recurrence)
  ) {
    return null;
  }
  const label = (recurrence as { label?: unknown }).label;
  return typeof label === "string" && label.trim().length > 0 ? label : null;
};
