import type { HomeTaskView, TaskPriority, TaskProjection, TaskRecord, TaskScope, TaskStatus } from "./types";

const statusLabels: Record<TaskStatus, string> = {
  todo: "To do",
  in_progress: "In progress",
  done: "Done",
  cancelled: "Cancelled"
};

const priorityLabels: Record<Exclude<TaskPriority, null>, string> = {
  urgent: "Urgent",
  high: "High",
  medium: "Medium",
  low: "Low"
};

const statusRank: Record<TaskStatus, number> = {
  in_progress: 0,
  todo: 1,
  done: 2,
  cancelled: 3
};

const priorityRank: Record<Exclude<TaskPriority, null>, number> = {
  urgent: 0,
  high: 1,
  medium: 2,
  low: 3
};

export const isTaskOpen = (status: TaskStatus): boolean => status !== "done" && status !== "cancelled";

export const projectTask = (task: TaskRecord): HomeTaskView => {
  const contextLabel = task.projectName ?? task.spaceName ?? "Home";

  return {
    id: task.id,
    spaceId: task.spaceId ?? null,
    title: task.title,
    recurrenceText: task.recurrenceText ?? null,
    status: task.status,
    statusLabel: statusLabels[task.status],
    dueLabel: task.dueText?.trim() || null,
    priority: task.priority ?? null,
    priorityLabel: task.priority ? priorityLabels[task.priority] : null,
    contextLabel,
    isComplete: !isTaskOpen(task.status)
  };
};

export const sortHomeTasks = (tasks: HomeTaskView[]): HomeTaskView[] =>
  [...tasks].sort((left, right) => {
    const statusDelta = statusRank[left.status] - statusRank[right.status];
    if (statusDelta !== 0) {
      return statusDelta;
    }

    const leftPriority = left.priority ? priorityRank[left.priority] : 4;
    const rightPriority = right.priority ? priorityRank[right.priority] : 4;
    if (leftPriority !== rightPriority) {
      return leftPriority - rightPriority;
    }

    return left.title.localeCompare(right.title) || left.id.localeCompare(right.id);
  });

export const projectTasks = (tasks: TaskRecord[], options: { scope: TaskScope }): TaskProjection => {
  const projectedTasks = tasks
    .filter((task) => options.scope === "all" || task.relevance === "relevant")
    .map(projectTask);
  const sortedTasks = sortHomeTasks(projectedTasks);

  return {
    scope: options.scope,
    tasks: sortedTasks,
    totalTasks: sortedTasks.length,
    openTasks: sortedTasks.filter((task) => !task.isComplete).length
  };
};
