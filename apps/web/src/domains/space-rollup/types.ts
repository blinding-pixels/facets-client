import type { SpacesReadModelProjectDto } from "@facets/contracts";
import type { CalendarEventDraft } from "../calendar";
import type { ReminderRecord } from "../reminder";
import type { TaskRecord } from "../task";

export interface SpaceRollupMetric {
  id: string;
  label: string;
  value: number;
}

export interface SpaceRollupHighlight {
  id: string;
  kind: "task" | "event" | "reminder";
  title: string;
  projectName: string;
  detail: string;
}

export interface SpaceRollupProjection {
  summary: string;
  metrics: SpaceRollupMetric[];
  highlights: SpaceRollupHighlight[];
  unreadReason: string | null;
}

export interface BuildSpaceRollupInput {
  now: Date;
  projects: SpacesReadModelProjectDto[];
  tasks: TaskRecord[];
  events: CalendarEventDraft[];
  reminders: ReminderRecord[];
  unreadReason: string | null;
}
