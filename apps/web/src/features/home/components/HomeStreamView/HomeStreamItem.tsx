import type { HomeStreamItemView } from "../../../../domains/stream";

interface HomeStreamItemProps {
  item: HomeStreamItemView;
  onOpenItem?: (itemId: string) => void;
}

const streamItemClassName =
  "flex min-h-[calc(var(--space-xl)+var(--space-lg))] gap-sm rounded-control border border-border-muted bg-surface-low p-sm text-text";

export const HomeStreamItem = ({ item, onOpenItem }: HomeStreamItemProps) => {
  const label = [
    item.title,
    item.kindLabel,
    item.sourceLabel,
    item.timestampLabel,
    item.isUnseen ? "New" : null
  ].filter(Boolean).join(", ");

  const content = (
    <>
      <span className="mt-3xs h-md w-md flex-none rounded-full border-2 border-border-muted" aria-hidden="true" />
      <span className="grid min-w-0 gap-2xs">
        <span className="flex flex-wrap gap-xs text-label-sm text-text-secondary">
          <span>{item.kindLabel}</span>
          <span>{item.sourceLabel}</span>
          <span>{item.timestampLabel}</span>
          {item.isUnseen ? <strong>New</strong> : null}
        </span>
        <strong>{item.title}</strong>
        {item.body ? <span className="flex flex-wrap gap-xs text-label-sm text-text-secondary">{item.body}</span> : null}
      </span>
    </>
  );

  if (onOpenItem) {
    return (
      <button
        type="button"
        className={`${streamItemClassName} text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring`}
        aria-label={label}
        onClick={() => onOpenItem(item.id)}
      >
        {content}
      </button>
    );
  }

  return (
    <article className={streamItemClassName} aria-label={label}>
      {content}
    </article>
  );
};
