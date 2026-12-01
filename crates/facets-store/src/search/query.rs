use std::cmp::Ordering;

use crate::StoreError;
use rusqlite::Connection;

use super::{SearchIndexQuery, SearchIndexResultRow};

const MAX_RERANK_CANDIDATES: usize = 1000;

pub(crate) struct SearchIndexCandidate {
    pub search_id: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
    pub title: String,
    pub body: String,
    pub updated_at: Option<String>,
    pub raw_rank: f64,
}

pub(crate) fn query_search_index(
    connection: &mut Connection,
    query: SearchIndexQuery,
) -> Result<Vec<SearchIndexResultRow>, StoreError> {
    super::validate_search_index_query(&query)?;
    let match_terms = build_fts_match_terms(&query.text);
    if match_terms.is_empty() {
        return Ok(vec![]);
    }
    let match_query = match_terms.join(" AND ");
    let readable_space_placeholders = (0..query.readable_space_ids.len())
        .map(|index| format!("?{}", index + match_terms.len() + 3))
        .collect::<Vec<_>>()
        .join(", ");
    let readable_space = |column: &str| format!("{column} IN ({readable_space_placeholders})");
    let term_matches = (0..match_terms.len())
        .map(|index| {
            let parameter = index + 3;
            format!(
                "term_{index}_title_hits AS MATERIALIZED (
                    SELECT rowid AS document_rowid, bm25(document_plaintext_search_rows_fts) AS rank
                    FROM document_plaintext_search_rows_fts
                    WHERE document_plaintext_search_rows_fts MATCH ?{parameter}
                 ),
                 term_{index}_part_hits AS MATERIALIZED (
                    SELECT rowid AS part_id, bm25(document_plaintext_search_parts_fts) AS rank
                    FROM document_plaintext_search_parts_fts
                    WHERE document_plaintext_search_parts_fts MATCH ?{parameter}
                 ),"
            )
        })
        .collect::<String>();
    let document_term_hits = (0..match_terms.len())
        .map(|index| {
            format!(
                "SELECT {index} AS term_index, document_rows.rowid AS document_rowid, hits.rank AS rank
                 FROM term_{index}_title_hits AS hits
                 JOIN document_plaintext_search_rows AS document_rows
                   ON document_rows.rowid = hits.document_rowid
                 UNION ALL
                 SELECT {index} AS term_index, document_rows.rowid AS document_rowid, hits.rank AS rank
                 FROM term_{index}_part_hits AS hits
                 JOIN document_plaintext_search_parts AS parts
                   ON parts.id = hits.part_id
                 JOIN document_plaintext_search_rows AS document_rows
                   ON document_rows.search_row_id = parts.search_row_id"
            )
        })
        .collect::<Vec<_>>()
        .join("\n UNION ALL \n");

    let mut statement = connection.prepare(&format!(
        r#"
        WITH {term_matches}
        document_term_hits AS (
            {document_term_hits}
        ),
        document_hits AS (
            SELECT document_rowid, MIN(rank) AS rank
            FROM document_term_hits
            GROUP BY document_rowid
            HAVING COUNT(DISTINCT term_index) = {term_count}
        ),
        search_hits AS (
            SELECT
              rows.search_id AS search_id,
              rows.entity_kind AS entity_kind,
              rows.entity_id AS entity_id,
              rows.space_id AS space_id,
              rows.source_project_id AS source_project_id,
              rows.title AS title,
              rows.body AS body,
              rows.updated_at AS updated_at,
              bm25(search_metadata_rows_fts) AS rank
            FROM search_metadata_rows_fts
            JOIN search_metadata_rows AS rows
              ON rows.rowid = search_metadata_rows_fts.rowid
            WHERE search_metadata_rows_fts MATCH ?1
              AND (rows.space_id IS NULL OR {metadata_space_readable})

            UNION ALL

            SELECT
              document_rows.search_row_id AS search_id,
              'document' AS entity_kind,
              document_rows.document_id AS entity_id,
              document_rows.space_id AS space_id,
              document_rows.source_project_id AS source_project_id,
              document_rows.title AS title,
              NULL AS body,
              document_rows.updated_at AS updated_at,
              document_hits.rank AS rank
            FROM document_hits
            JOIN document_plaintext_search_rows AS document_rows
              ON document_rows.rowid = document_hits.document_rowid
            WHERE {document_space_readable}
              AND EXISTS (
                SELECT 1 FROM local_surface_bindings AS binding
                WHERE binding.scope_id = document_rows.space_id
                  AND binding.display_id = document_rows.document_id
                  AND binding.pending_removal_structure_sequence IS NULL
              )

            UNION ALL

            SELECT
              file_rows.search_row_id AS search_id,
              'file' AS entity_kind,
              file_rows.file_id AS entity_id,
              file_rows.space_id AS space_id,
              file_rows.source_project_id AS source_project_id,
              file_rows.title AS title,
              file_rows.body AS body,
              file_rows.updated_at AS updated_at,
              bm25(file_search_rows_fts) AS rank
            FROM file_search_rows_fts
            JOIN file_search_rows AS file_rows
              ON file_rows.rowid = file_search_rows_fts.rowid
            WHERE file_search_rows_fts MATCH ?1
              AND {file_space_readable}
        )
        SELECT
          search_id,
          entity_kind,
          entity_id,
          space_id,
          source_project_id,
          title,
          body,
          updated_at,
          rank
        FROM search_hits
        ORDER BY rank ASC, title COLLATE NOCASE ASC, search_id ASC
        LIMIT ?2
        "#,
        term_count = match_terms.len(),
        metadata_space_readable = readable_space("rows.space_id"),
        document_space_readable = readable_space("document_rows.space_id"),
        file_space_readable = readable_space("file_rows.space_id"),
    ))?;

    let rerank_limit = rerank_candidate_limit(query.limit);
    let mut parameters: Vec<Box<dyn rusqlite::ToSql>> =
        vec![
            Box::new(match_query),
            Box::new(i64::try_from(rerank_limit).map_err(
                |std::num::TryFromIntError { .. }| StoreError::NumericRange {
                    field: crate::StoreNumericField::SearchQueryQuerySearchIndexCheckRerankLimit,
                    prior_cause: None,
                },
            )?),
        ];
    parameters.extend(
        match_terms
            .into_iter()
            .map(|term| Box::new(term) as Box<dyn rusqlite::ToSql>),
    );
    parameters.extend(
        query
            .readable_space_ids
            .iter()
            .map(|space_id| Box::new(space_id.as_str().to_string()) as Box<dyn rusqlite::ToSql>),
    );
    let mut rows = statement.query(rusqlite::params_from_iter(parameters.iter()))?;
    let mut candidates = Vec::new();
    while let Some(row) = rows.next()? {
        candidates.push(SearchIndexCandidate {
            search_id: row.get("search_id")?,
            entity_kind: row.get("entity_kind")?,
            entity_id: row.get("entity_id")?,
            space_id: row
                .get::<_, Option<String>>("space_id")
                .map(|value| value.map(Into::into))?,
            source_project_id: row.get("source_project_id")?,
            title: row.get("title")?,
            body: row.get::<_, Option<String>>("body")?.unwrap_or_default(),
            updated_at: row.get("updated_at")?,
            raw_rank: row.get("rank")?,
        });
    }
    drop(rows);
    drop(statement);
    for candidate in candidates
        .iter_mut()
        .filter(|candidate| candidate.entity_kind == "document")
    {
        candidate.body = super::load_document_search_body(connection, &candidate.search_id)?;
    }
    Ok(rank_search_candidates(candidates, &query))
}

pub(crate) fn rank_search_candidates(
    candidates: Vec<SearchIndexCandidate>,
    query: &SearchIndexQuery,
) -> Vec<SearchIndexResultRow> {
    let query_text = query.text.trim().to_lowercase();
    let terms = snippet_terms(&query.text);
    let mut scored = candidates
        .into_iter()
        .take(rerank_candidate_limit(query.limit))
        .map(|candidate| {
            let score = ranking_score(&candidate, &query_text, &terms, query);
            (score, candidate)
        })
        .collect::<Vec<_>>();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        left_score
            .space_group
            .cmp(&right_score.space_group)
            .then_with(|| left_score.match_tier.cmp(&right_score.match_tier))
            .then_with(|| right_score.context_score.cmp(&left_score.context_score))
            .then_with(|| right_score.recency_key.cmp(&left_score.recency_key))
            .then_with(|| {
                left.raw_rank
                    .partial_cmp(&right.raw_rank)
                    .unwrap_or(Ordering::Equal)
            })
            .then_with(|| left_score.title_sort_key.cmp(&right_score.title_sort_key))
            .then_with(|| left.search_id.cmp(&right.search_id))
    });
    scored.truncate(query.limit);
    scored
        .into_iter()
        .map(|(_, candidate)| SearchIndexResultRow {
            snippet: build_snippet(&candidate.title, &candidate.body, &query.text),
            search_id: candidate.search_id,
            entity_kind: candidate.entity_kind,
            entity_id: candidate.entity_id,
            space_id: candidate.space_id,
            source_project_id: candidate.source_project_id,
            title: candidate.title,
            updated_at: candidate.updated_at,
        })
        .collect()
}

pub(crate) fn rerank_candidate_limit(limit: usize) -> usize {
    limit.saturating_mul(20).clamp(limit, MAX_RERANK_CANDIDATES)
}

struct SearchRankingScore {
    space_group: u8,
    match_tier: u8,
    context_score: u8,
    recency_key: String,
    title_sort_key: String,
}

fn ranking_score(
    candidate: &SearchIndexCandidate,
    query_text: &str,
    terms: &[String],
    query: &SearchIndexQuery,
) -> SearchRankingScore {
    let match_tier = match_tier(candidate, query_text, terms);
    SearchRankingScore {
        space_group: space_group(candidate, match_tier, query.context.as_ref()),
        match_tier,
        context_score: context_score(candidate, query.context.as_ref()),
        recency_key: candidate.updated_at.clone().unwrap_or_default(),
        title_sort_key: candidate.title.to_lowercase(),
    }
}

fn match_tier(candidate: &SearchIndexCandidate, query_text: &str, terms: &[String]) -> u8 {
    let title = candidate.title.to_lowercase();
    let body = candidate.body.to_lowercase();

    if !query_text.is_empty() && title == query_text {
        return 0;
    }
    if !query_text.is_empty() && title.contains(query_text) {
        return 1;
    }
    if !terms.is_empty() && terms.iter().all(|term| title.contains(term)) {
        return 2;
    }
    if !query_text.is_empty() && body.contains(query_text) {
        return 3;
    }
    4
}

fn space_group(
    candidate: &SearchIndexCandidate,
    match_tier: u8,
    context: Option<&super::SearchIndexQueryContext>,
) -> u8 {
    let Some(current_space_id) = context
        .filter(|context| matches!(context.route_kind.as_str(), "space" | "project"))
        .and_then(|context| context.space_id.as_ref())
    else {
        return 0;
    };
    if match_tier == 0 {
        0
    } else if candidate.space_id.as_ref() == Some(current_space_id) {
        1
    } else {
        2
    }
}

fn context_score(
    candidate: &SearchIndexCandidate,
    context: Option<&super::SearchIndexQueryContext>,
) -> u8 {
    let Some(context) = context else {
        return 0;
    };

    match context.route_kind.as_str() {
        "project"
            if context.space_id.as_ref() == candidate.space_id.as_ref()
                && context.source_project_id.as_ref() == candidate.source_project_id.as_ref() =>
        {
            2
        }
        "project" | "space" if context.space_id.as_ref() == candidate.space_id.as_ref() => 1,
        _ => 0,
    }
}

pub(crate) fn build_fts_match_terms(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|term| term.trim_matches(|character| character == '"' || character == '\''))
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{}\"*", term.replace('"', "\"\"")))
        .collect()
}

pub(crate) fn build_snippet(
    title: &str,
    body: &str,
    query: &str,
) -> Option<super::SearchResultSnippet> {
    let terms = snippet_terms(query);
    if terms.is_empty() {
        return None;
    }

    let (source, text) = if contains_any_term(title, &terms) || body.trim().is_empty() {
        ("title", title)
    } else {
        ("body", body)
    };
    if text.trim().is_empty() {
        return None;
    }

    let excerpt = bounded_excerpt(text, &terms, 180);
    let matched_ranges = matched_ranges_utf16(&excerpt, &terms);
    Some(super::SearchResultSnippet {
        text: excerpt,
        matched_ranges,
        source: source.to_string(),
    })
}

fn snippet_terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|term| term.trim_matches(|character| character == '"' || character == '\''))
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(|term| term.to_lowercase())
        .collect()
}

fn contains_any_term(text: &str, terms: &[String]) -> bool {
    terms
        .iter()
        .any(|term| first_term_range(text, term).is_some())
}

fn bounded_excerpt(text: &str, terms: &[String], max_chars: usize) -> String {
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text.to_string();
    }

    let first_match_byte = earliest_match_byte(text, terms).unwrap_or(0);
    let first_match_char = text[..first_match_byte].chars().count();
    let mut start_char = first_match_char.saturating_sub(60);
    let mut end_char = (start_char + max_chars).min(total_chars);
    if end_char == total_chars {
        start_char = total_chars.saturating_sub(max_chars);
        end_char = total_chars;
    }

    let start_byte = byte_index_for_char(text, start_char);
    let end_byte = byte_index_for_char(text, end_char);
    text[start_byte..end_byte].to_string()
}

fn byte_index_for_char(text: &str, target_char: usize) -> usize {
    if target_char == 0 {
        return 0;
    }
    text.char_indices()
        .nth(target_char)
        .map(|(byte_index, _)| byte_index)
        .unwrap_or(text.len())
}

fn earliest_match_byte(text: &str, terms: &[String]) -> Option<usize> {
    terms
        .iter()
        .filter_map(|term| first_term_range(text, term).map(|range| range.0))
        .min()
}

fn matched_ranges_utf16(text: &str, terms: &[String]) -> Vec<super::SearchSnippetRange> {
    let mut ranges = Vec::new();

    for term in terms {
        for (start_byte, end_byte) in term_ranges(text, term) {
            ranges.push(super::SearchSnippetRange {
                start: text[..start_byte].encode_utf16().count(),
                end: text[..end_byte].encode_utf16().count(),
            });
        }
    }

    ranges.sort_by_key(|range| (range.start, range.end));
    ranges.dedup_by(|left, right| left.start == right.start && left.end == right.end);
    ranges
}

fn first_term_range(text: &str, term_lower: &str) -> Option<(usize, usize)> {
    term_ranges(text, term_lower).into_iter().next()
}

fn term_ranges(text: &str, term_lower: &str) -> Vec<(usize, usize)> {
    if term_lower.is_empty() {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    for (start_byte, _) in text.char_indices() {
        if let Some(end_byte) = match_term_at(text, start_byte, term_lower) {
            ranges.push((start_byte, end_byte));
        }
    }
    ranges
}

fn match_term_at(text: &str, start_byte: usize, term_lower: &str) -> Option<usize> {
    let mut folded = String::new();
    for (relative_byte, character) in text[start_byte..].char_indices() {
        folded.extend(character.to_lowercase());
        let end_byte = start_byte + relative_byte + character.len_utf8();
        if folded == term_lower {
            return Some(end_byte);
        }
        if !term_lower.starts_with(&folded) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        bounded_excerpt, byte_index_for_char, rerank_candidate_limit, MAX_RERANK_CANDIDATES,
    };

    #[test]
    fn search_rerank_candidate_limit_is_bounded() {
        assert_eq!(rerank_candidate_limit(1), 20);
        assert_eq!(rerank_candidate_limit(100), MAX_RERANK_CANDIDATES);
    }

    #[test]
    fn byte_index_for_char_returns_utf8_boundaries() {
        let text = "a😀語b";

        assert_eq!(byte_index_for_char(text, 0), 0);
        assert_eq!(byte_index_for_char(text, 1), "a".len());
        assert_eq!(byte_index_for_char(text, 2), "a😀".len());
        assert_eq!(byte_index_for_char(text, 3), "a😀語".len());
        assert_eq!(byte_index_for_char(text, 4), text.len());
        assert_eq!(byte_index_for_char(text, 99), text.len());
    }

    #[test]
    fn bounded_excerpt_slices_multibyte_text_on_char_boundaries() {
        let text = format!("{}一致{}🙂", "前".repeat(100), "後".repeat(100));
        let excerpt = bounded_excerpt(&text, &["一致".to_string()], 180);

        assert_eq!(excerpt.chars().count(), 180);
        assert!(excerpt.contains("一致"));
        assert!(excerpt.starts_with('前'));
        assert!(excerpt.ends_with('🙂'));
    }
}
