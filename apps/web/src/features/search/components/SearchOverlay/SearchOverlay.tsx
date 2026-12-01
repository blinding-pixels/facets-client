import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import { useRef, type ReactNode } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import type { SearchOverlayRuntime } from "../../runtime";

interface SearchOverlayProps {
  id: string;
  onClose: () => void;
  onSelectResult: (routePath: string) => void;
  runtime: SearchOverlayRuntime;
}

const inputClassName =
  "w-full rounded-control border border-border-muted bg-surface px-sm py-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const SearchOverlay = ({ id, onClose, onSelectResult, runtime }: SearchOverlayProps) => {
  const measurementRef = useReadMeasurementCommit(["search"], runtime.phase === "ready");
  const inputRef = useRef<HTMLInputElement | null>(null);

  return (
    <ModalDialog
      id={id}
      labelledBy={`${id}-heading`}
      initialFocusRef={inputRef}
      onDismiss={onClose}
      placement="top"
    >
        <div ref={measurementRef} className="flex items-start justify-between gap-md">
          <h2 id={`${id}-heading`} className="m-0 font-serif text-heading-3 tracking-heading">
            Search across Facets
          </h2>
          <button
            type="button"
            className="rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            aria-label="Close search"
            onClick={onClose}
          >
            Close
          </button>
        </div>

        <label className="sr-only" htmlFor={`${id}-input`}>
          Search across Facets
        </label>
        <input
          id={`${id}-input`}
          ref={inputRef}
          type="search"
          value={runtime.query}
          className={inputClassName}
          placeholder="Type to search across Facets"
          onChange={(event) => runtime.setQuery(event.target.value)}
        />

        {runtime.phase === "empty" ? (
          <p role="status" className="m-0 text-text-secondary">
            Start typing to search across Home, Spaces, and Projects.
          </p>
        ) : null}
        {runtime.phase === "unavailable" ? (
          <p role="status" className="m-0 text-text-secondary">
            {runtime.unavailableMessage ?? "Search is unavailable."}
          </p>
        ) : null}
        {runtime.phase === "ready" ? (
          runtime.results.length === 0 ? (
            <p role="status" className="m-0 text-text-secondary">
              No results matched that search.
            </p>
          ) : (
            <ul aria-label="Search results" className="m-0 grid list-none gap-xs p-0">
              {runtime.results.map((result) => (
                <li key={result.id}>
                  <button
                    type="button"
                    className="grid w-full gap-2xs rounded-control border border-border-muted bg-surface-low px-sm py-sm text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                    onClick={() => {
                      onSelectResult(result.routePath);
                      onClose();
                    }}
                  >
                    <span className="font-bold">{result.title}</span>
                    <span className="text-label-sm text-text-secondary">
                      {result.subtitle ?? result.kind}
                    </span>
                    {result.snippet ? (
                      <p className="m-0 text-sm leading-snug text-text-secondary" aria-label={`Match: ${result.snippet.text}`}>
                        <span aria-hidden="true">{renderSnippet(result.snippet)}</span>
                      </p>
                    ) : null}
                  </button>
                </li>
              ))}
            </ul>
          )
        ) : null}
    </ModalDialog>
  );
};

type Snippet = NonNullable<SearchOverlayRuntime["results"][number]["snippet"]>;

const renderSnippet = (snippet: Snippet) => {
  const ranges = normalizeRanges(snippet.text, snippet.matchedRanges);
  if (ranges.length === 0) {
    return snippet.text;
  }

  const parts: ReactNode[] = [];
  let cursor = 0;
  ranges.forEach((range, index) => {
    if (range.start > cursor) {
      parts.push(<span key={`text-${index}`}>{snippet.text.slice(cursor, range.start)}</span>);
    }
    parts.push(
      <mark key={`match-${index}`} className="rounded-sm bg-warning-subtle px-2xs text-text">
        {snippet.text.slice(range.start, range.end)}
      </mark>
    );
    cursor = range.end;
  });

  if (cursor < snippet.text.length) {
    parts.push(<span key="text-end">{snippet.text.slice(cursor)}</span>);
  }

  return parts;
};

const normalizeRanges = (text: string, ranges: Snippet["matchedRanges"]): Snippet["matchedRanges"] => {
  const textLength = text.length;
  const normalized = ranges
    .map((range) => ({
      start: Math.max(0, Math.min(range.start, textLength)),
      end: Math.max(0, Math.min(range.end, textLength))
    }))
    .filter((range) => range.end > range.start)
    .sort((left, right) => left.start - right.start || left.end - right.end);

  const merged: Snippet["matchedRanges"] = [];
  for (const range of normalized) {
    const previous = merged.at(-1);
    if (previous && range.start <= previous.end) {
      previous.end = Math.max(previous.end, range.end);
    } else {
      merged.push({ ...range });
    }
  }
  return merged;
};
