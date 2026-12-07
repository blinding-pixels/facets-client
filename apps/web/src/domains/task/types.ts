import type { SpaceOperationalAssigneeDto } from "@facets/contracts";
import type { TaskDue } from "./taskDue";

export type TaskStatus = "todo" | "in_progress" | "done" | "cancelled";
export type TaskPriority = "urgent" | "high" | "medium" | "low" | null;
export type TaskScope = "relevant" | "all";

export interface TaskRecord {
  id: string;
  title: string;
  recurrenceText?: string | null;
  status: TaskStatus;
  due?: TaskDue | null;
  dueText?: string | null;
  updatedAt?: string | null;
  priority?: TaskPriority;
  spaceId?: string | null;
  spaceName?: string | null;
  projectId?: string | null;
  projectName?: string | null;
  assignees?: SpaceOperationalAssigneeDto[];
  relevance: TaskScope;
}

export interface HomeTaskView {
  id: string;
  spaceId: string | null;
  title: string;
  recurrenceText?: string | null;
  status: TaskStatus;
  statusLabel: string;
  dueLabel: string | null;
  priority: TaskPriority;
  priorityLabel: string | null;
  contextLabel: string | null;
  assignees: SpaceOperationalAssigneeDto[];
  isComplete: boolean;
}

export interface TaskProjection {
  scope: TaskScope;
  tasks: HomeTaskView[];
  totalTasks: number;
  openTasks: number;
}
