import { useId, useRef } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import type { DocumentExportImagesAnswer, DocumentExportImagesPrompt } from "../../types";

interface ExportImagesPromptProps {
  prompt: DocumentExportImagesPrompt;
  onAnswer: (answer: DocumentExportImagesAnswer) => void;
}

const buttonClassName =
  "rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

const images = (count: number) => (count === 1 ? "1 image" : `${count} images`);

export const ExportImagesPrompt = ({ prompt, onAnswer }: ExportImagesPromptProps) => {
  const headingId = useId();
  const descriptionId = useId();
  const firstButtonRef = useRef<HTMLButtonElement | null>(null);
  const heading = prompt.downloadFailed
    ? `${images(prompt.count)} couldn't be downloaded`
    : "Some images aren't on this device";
  const description = prompt.downloadFailed
    ? "Check your connection and export again, or continue without them. Facets uses the smaller copy it has of each one."
    : `${images(prompt.count)} in this document ${prompt.count === 1 ? "is" : "are"} only here as a smaller copy. Download the full ${prompt.count === 1 ? "image" : "images"} first, or continue without them and Facets uses the smaller copy.`;
  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      initialFocusRef={firstButtonRef}
      onDismiss={() => onAnswer("cancel")}
      restoreFocusOnClose
      size="compact"
    >
      <header className="grid gap-2xs">
        <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
          {heading}
        </h2>
        <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
          {description}
        </p>
      </header>
      <div className="flex flex-wrap justify-end gap-xs">
        <button type="button" onClick={() => onAnswer("cancel")} className={`${buttonClassName} text-text-secondary`}>
          Cancel
        </button>
        <button
          ref={prompt.downloadFailed ? firstButtonRef : undefined}
          type="button"
          onClick={() => onAnswer("continue")}
          className={buttonClassName}
        >
          Continue without them
        </button>
        {prompt.downloadFailed ? null : (
          <button ref={firstButtonRef} type="button" onClick={() => onAnswer("download")} className={buttonClassName}>
            {prompt.count === 1 ? "Download it" : "Download them"}
          </button>
        )}
      </div>
    </ModalDialog>
  );
};
