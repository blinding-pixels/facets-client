import type { RefObject } from "react";
import { BusyButton } from "../../../../ui/BusyButton";

interface FilesToolbarProps {
  buttonRef: RefObject<HTMLButtonElement | null>;
  disabled: boolean;
  heading: string;
  isUploading: boolean;
  onRequestUpload: () => void;
}

export const FilesToolbar = ({
  buttonRef,
  disabled,
  heading,
  isUploading,
  onRequestUpload
}: FilesToolbarProps) => (
  <div className="flex flex-wrap items-center justify-between gap-sm">
      <div className="grid gap-2xs">
        <h2 id="project-files-heading" className="m-0 font-serif text-heading-3 tracking-heading">
          {heading}
        </h2>
      </div>
    <BusyButton
      ref={buttonRef}
      type="button"
      onClick={onRequestUpload}
      disabled={disabled}
      busy={isUploading}
      className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70"
    >
      {isUploading ? "Preparing…" : "Add file"}
    </BusyButton>
  </div>
);
