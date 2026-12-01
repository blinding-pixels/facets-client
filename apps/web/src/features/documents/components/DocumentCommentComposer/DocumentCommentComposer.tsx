interface DocumentCommentComposerProps {
  anchorLabel: string;
  draft: string;
  onCancel: () => void;
  onChange: (value: string) => void;
  onSubmit: () => void;
}

export const DocumentCommentComposer = ({
  anchorLabel,
  draft,
  onCancel,
  onChange,
  onSubmit
}: DocumentCommentComposerProps) => (
  <section className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="document-comment-composer-heading">
    <div className="grid gap-2xs">
      <h3 id="document-comment-composer-heading" className="m-0 font-serif text-heading-3 tracking-heading">
        New comment
      </h3>
      <p className="m-0 text-body-sm text-text-secondary">Anchor: {anchorLabel}</p>
    </div>
    <label className="grid gap-2xs">
      <span className="text-label-sm font-bold text-text-secondary">Comment body</span>
      <textarea
        value={draft}
        onChange={(event) => onChange(event.target.value)}
        className="min-h-32 rounded-panel border border-border-muted bg-surface-highest px-sm py-sm text-text"
        aria-label="Document comment body"
      />
    </label>
    <div className="flex flex-wrap items-center gap-sm">
      <button
        type="button"
        onClick={onSubmit}
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text"
        aria-label="Submit comment"
      >
        Submit comment
      </button>
      <button
        type="button"
        onClick={onCancel}
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text"
        aria-label="Cancel comment"
      >
        Cancel
      </button>
    </div>
  </section>
);
