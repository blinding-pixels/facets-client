import type { ProjectFileItem } from "../../types";

interface FilesManifestRowProps {
  file: ProjectFileItem;
  onSelect: (fileId: string) => void;
  registerButton: (fileId: string, node: HTMLButtonElement | null) => void;
}

export const FilesManifestRow = ({
  file,
  onSelect,
  registerButton
}: FilesManifestRowProps) => (
  <li className="grid gap-2xs">
    <button
      ref={(node) => {
        registerButton(file.fileId, node);
      }}
      type="button"
      onClick={() => onSelect(file.fileId)}
      aria-pressed={file.selected}
      className="grid w-full gap-2xs rounded-control border border-border-muted bg-surface-highest px-sm py-sm text-left text-text"
    >
      <span className="font-semibold">{file.displayName}</span>
      <span className="text-body-sm text-text-secondary">
        {file.plaintextSizeLabel}
      </span>
      <span className="text-body-sm text-text-secondary">
        {file.materializationLabel ? `${file.materializationLabel} · ` : ""}Updated {file.updatedAtLabel}
      </span>
      <span className="text-body-sm text-text-secondary">{file.uploadLabel}</span>
    </button>
      {file.uploadState === "uploading" || file.uploadState === "finalizing" ? (
        <progress
          aria-label={`${file.displayName}: upload progress`}
          className="w-full"
          max={100}
          value={file.uploadState === "finalizing" ? 100 : (file.uploadProgressPercent ?? 0)}
        />
      ) : file.uploadState === "durable" ? (
        <progress
          aria-label={`${file.displayName}: upload complete`}
          className="w-full"
          max={1}
          value={1}
        />
      ) : null}
  </li>
);
