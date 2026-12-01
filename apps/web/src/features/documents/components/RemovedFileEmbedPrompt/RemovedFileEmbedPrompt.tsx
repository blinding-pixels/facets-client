import type { RemovedFileEmbed } from "../../types";

interface RemovedFileEmbedPromptProps {
  removed: RemovedFileEmbed;
  onKeep: () => void;
  onDelete: () => void;
}

const documentTitles = new Intl.ListFormat("en", { type: "conjunction" });

const buttonClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text";

export const RemovedFileEmbedPrompt = ({ removed, onKeep, onDelete }: RemovedFileEmbedPromptProps) => (
  <section
    className="flex flex-wrap items-center gap-sm rounded-panel border border-border-muted bg-surface-highest p-sm"
    aria-label={`Removed file ${removed.displayName}`}
  >
    <p className="m-0 text-body-sm text-text-secondary" role="status">
      {removed.usedElsewhere.length === 0
        ? `Delete '${removed.displayName}' from Files too? Deleting it here will remove it from Files as well.`
        : `'${removed.displayName}' is also used in ${
            removed.usedElsewhere.length === 1 ? "the document" : "the documents"
          } ${documentTitles.format(removed.usedElsewhere.map((title) => `'${title}'`))}. Deleting it here will remove it from Files and from ${
            removed.usedElsewhere.length === 1 ? "that document" : "those documents"
          } as well.`}
    </p>
    <button type="button" onClick={onKeep} className={buttonClassName}>
      Keep in Files
    </button>
    <button type="button" onClick={onDelete} className={`${buttonClassName} text-danger`}>
      Continue
    </button>
  </section>
);
