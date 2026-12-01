import type { ProjectFilesSurfaceTarget } from "../types";

export type FilesScope = ProjectFilesSurfaceTarget;

export const normalizeFilesScope = (
  target: ProjectFilesSurfaceTarget | null
): ProjectFilesSurfaceTarget | null => {
  if (!target || !target.spaceId.trim()) {
    return null;
  }

  if ((target.scope ?? "project") === "project" && !target.sourceProjectId?.trim()) {
    return null;
  }

  if (target.sourceProjectId && target.scope === "space") {
    return null;
  }

  return {
    ...target,
    scope: target.scope ?? "project",
    sourceProjectId: target.scope === "space" ? null : target.sourceProjectId
  };
};
