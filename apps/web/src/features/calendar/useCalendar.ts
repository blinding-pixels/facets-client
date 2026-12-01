import type { CalendarContext, CalendarProjection } from "../../domains/calendar";

export interface CalendarViewModel {
  context: CalendarContext;
  contextLabel: string;
  projection: CalendarProjection | null;
  weekFailed: boolean;
  shiftWeek: (weeks: number) => void;
  selectDate: (dateKey: string) => void;
}
