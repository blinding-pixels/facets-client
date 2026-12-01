import type { ProjectFileAssociatedProject } from "../../types";

interface FileProjectTagsProps {
  associatedProjects: ProjectFileAssociatedProject[];
}

export const FileProjectTags = ({ associatedProjects }: FileProjectTagsProps) => (
  <div className="grid gap-2xs">
    <p className="m-0 text-label-sm font-bold text-text-secondary">Project tags</p>
    {associatedProjects.length === 0 ? (
      <p className="m-0 text-body-sm text-text-secondary">No Project tags.</p>
    ) : (
      <ul className="m-0 flex list-none flex-wrap gap-2xs p-0" aria-label="Associated Projects">
        {associatedProjects.map((project) => (
          <li
            key={project.projectId}
            title={project.projectId}
            className="rounded-control border border-border-muted bg-surface-highest px-xs py-2xs text-body-sm text-text-secondary"
          >
            {project.name}
          </li>
        ))}
      </ul>
    )}
  </div>
);
