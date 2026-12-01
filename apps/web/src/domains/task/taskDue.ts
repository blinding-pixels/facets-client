import type { CaptureTaskDueDto } from "@facets/contracts";
import {
  localDateStart,
  parseIso,
  relativeDateTimeLabel,
  relativeDayLabel,
  startOfLocalDay
} from "../home-read-model";

export type TaskDue = CaptureTaskDueDto;

const taskDueDayStart = (due: TaskDue): Date | null => {
  if (due.kind === "date") {
    return localDateStart(due.date);
  }
  const at = parseIso(due.at);
  return at ? startOfLocalDay(at) : null;
};

export const taskDueSortInstant = (due: TaskDue): Date | null =>
  due.kind === "date" ? localDateStart(due.date) : parseIso(due.at);

export const taskDueDayLabel = (due: TaskDue, referenceDate: Date): string | null => {
  const day = taskDueDayStart(due);
  return day ? relativeDayLabel(day, referenceDate) : null;
};

export const taskDueDateTimeLabel = (due: TaskDue, referenceDate: Date): string | null =>
  due.kind === "date" ? taskDueDayLabel(due, referenceDate) : relativeDateTimeLabel(due.at, referenceDate);
