import type { ProjectFileItem } from "../../types";
import { FilesManifestRow } from "../FilesManifestRow";

interface FilesManifestListProps {
  files: ProjectFileItem[];
  onSelect: (fileId: string) => void;
  registerButton: (fileId: string, node: HTMLButtonElement | null) => void;
}

export const FilesManifestList = ({
  files,
  onSelect,
  registerButton
}: FilesManifestListProps) => (
  <section
    className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
    aria-labelledby="project-files-list-heading"
  >
    <div className="grid gap-2xs">
      <h3 id="project-files-list-heading" className="m-0 font-serif text-heading-3 tracking-heading">
        Shared files
      </h3>
    </div>
    <ul className="m-0 grid list-none gap-2xs p-0" aria-label="Project files">
      {files.map((file) => (
        <FilesManifestRow
          key={file.fileId}
          file={file}
          onSelect={onSelect}
          registerButton={registerButton}
        />
      ))}
    </ul>
  </section>
);
