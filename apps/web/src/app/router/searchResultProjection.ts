import {
  SEARCH_ENTITY_KINDS,
  type SearchEntityKindDto,
  type SearchResultDto
} from "@facets/contracts";
import { buildSearchResultHref } from "./searchResultHref";

export interface RoutedSearchResult {
  id: string;
  kind: SearchEntityKindDto;
  routePath: string;
  snippet: {
    text: string;
    matchedRanges: Array<{ start: number; end: number }>;
    source: "title" | "body";
  } | null;
  sourceProjectId: string | null;
  spaceId: string | null;
  subtitle: string | null;
  title: string;
}

export const projectSearchResult = (
  result: SearchResultDto
): RoutedSearchResult | null => {
  if (!isSearchEntityKind(result.kind)) {
    return null;
  }
  const routePath = buildSearchResultHref(result.target);
  if (!routePath) {
    return null;
  }
  let snippet: RoutedSearchResult["snippet"] = null;
  if (result.snippet) {
    const source = result.snippet.source;
    if (!isSnippetSource(source)) {
      return null;
    }
    snippet = {
      text: result.snippet.text,
      matchedRanges: result.snippet.matchedRanges,
      source
    };
  }

  return {
    id: result.id,
    kind: result.kind,
    routePath,
    snippet,
    sourceProjectId: result.sourceProjectId,
    spaceId: result.spaceId,
    subtitle: result.subtitle,
    title: result.title
  };
};

const isSearchEntityKind = (kind: string): kind is SearchEntityKindDto =>
  SEARCH_ENTITY_KINDS.some((candidate) => candidate === kind);

const isSnippetSource = (source: string): source is "title" | "body" =>
  source === "title" || source === "body";
