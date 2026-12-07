import type { SpaceOperationalAssigneeDto } from "@facets/contracts";

export type CalendarScope = "relevant" | "all";
export type CalendarContext = "home" | "space" | "project";

export interface CalendarAllDaySpan {
  readonly startDate: string;
  readonly endDate: string;
}

export interface CalendarEventDraft {
  id: string;
  title: string;
  recurrenceText?: string | null;
  start: string;
  end: string;
  allDay?: CalendarAllDaySpan | null;
  timezone: string;
  location?: string | null;
  updatedAt?: string | null;
  spaceId?: string | null;
  spaceName?: string | null;
  projectId?: string | null;
  projectName?: string | null;
  assignees?: SpaceOperationalAssigneeDto[];
  relevance: CalendarScope;
}

export interface CalendarEventView {
  id: string;
  recordId: string;
  spaceId: string | null;
  title: string;
  recurrenceText: string | null;
  occurrence: string | null;
  timeLabel: string;
  location: string | null;
  contextLabel: string;
  assignees: SpaceOperationalAssigneeDto[];
}

export interface CalendarDayView {
  dateKey: string;
  label: string;
  isToday: boolean;
  isWeekend: boolean;
  events: CalendarEventView[];
}

export interface CalendarProjection {
  selectedDateKey: string;
  weekLabel: string;
  days: CalendarDayView[];
  selectedDay: CalendarDayView;
  previous: string;
  next: string;
}
