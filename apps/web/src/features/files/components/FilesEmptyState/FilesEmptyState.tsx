interface FilesEmptyStateProps {
  actionStatus: string | null;
  isUploading: boolean;
  readOnly?: boolean;
  scope: "project" | "space";
}

export const FilesEmptyState = ({ actionStatus, isUploading, readOnly = false, scope }: FilesEmptyStateProps) => (
  <section
    className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
    aria-labelledby="project-files-empty-heading"
  >
    <h3 id="project-files-empty-heading" className="m-0 font-serif text-heading-3 tracking-heading">
      No files yet
    </h3>
    <p role="status" aria-live="polite" className="m-0 text-body-sm text-text-secondary">
      {readOnly
        ? "No files were kept in this copy."
        : actionStatus ??
        (isUploading
        ? "Adding your file…"
          : `Add a file to this ${scope === "space" ? "Space" : "Project"}.`)}
    </p>
  </section>
);
