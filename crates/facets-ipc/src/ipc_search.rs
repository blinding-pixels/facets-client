use facets_runtime::{
    FacetsRuntime, QuerySearchRequest, SearchQueryContext, SearchResult, SearchResultSnippet,
    SearchResultTarget, SearchSnippetRange, DEFAULT_SEARCH_LIMIT, MAX_SEARCH_LIMIT,
};
use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};

use crate::OpaqueStoreErrorDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySearchRequestDto {
    pub query: String,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub context: Option<QuerySearchContextDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySearchContextDto {
    pub route_kind: String,
    #[serde(default)]
    pub space_id: Option<SpaceId>,
    #[serde(default)]
    pub source_project_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SearchResultTargetDto {
    HomeSection {
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
    },
    SpaceOverview {
        space_id: SpaceId,
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
        file_id: Option<String>,
    },
    ProjectSurface {
        space_id: SpaceId,
        source_project_id: String,
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
        document_id: Option<String>,
        file_id: Option<String>,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SearchResultSnippetRangeDto {
    pub start: usize,
    pub end: usize,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SearchResultSnippetDto {
    pub text: String,
    pub matched_ranges: Vec<SearchResultSnippetRangeDto>,
    pub source: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SearchResultDto {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub snippet: Option<SearchResultSnippetDto>,
    pub target: SearchResultTargetDto,
    pub space_id: Option<SpaceId>,
    pub source_project_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySearchResponseDto {
    pub results: Vec<SearchResultDto>,
}

pub fn query_search(
    runtime: &FacetsRuntime,
    request: QuerySearchRequestDto,
) -> Result<QuerySearchResponseDto, OpaqueStoreErrorDto> {
    let limit = request
        .limit
        .unwrap_or(DEFAULT_SEARCH_LIMIT)
        .clamp(1, MAX_SEARCH_LIMIT);
    let results = runtime
        .search()
        .query_search(QuerySearchRequest {
            query: request.query,
            limit,
            context: request.context.map(Into::into),
        })
        .map_err(|error| {
            runtime.record_search_failure(&error);
            crate::error_from_runtime_store(runtime, error)
        })?;

    Ok(QuerySearchResponseDto {
        results: results.into_iter().map(Into::into).collect(),
    })
}

impl From<QuerySearchContextDto> for SearchQueryContext {
    fn from(context: QuerySearchContextDto) -> Self {
        Self {
            route_kind: context.route_kind,
            space_id: context
                .space_id
                .map(facets_sync::SpaceId::into_string)
                .map(Into::into),
            source_project_id: context.source_project_id,
        }
    }
}

impl From<SearchResult> for SearchResultDto {
    fn from(result: SearchResult) -> Self {
        Self {
            id: result.id,
            kind: result.kind,
            title: result.title,
            subtitle: result.subtitle,
            snippet: result.snippet.map(Into::into),
            target: result.target.into(),
            space_id: result.space_id,
            source_project_id: result.source_project_id,
        }
    }
}

impl From<SearchResultSnippet> for SearchResultSnippetDto {
    fn from(snippet: SearchResultSnippet) -> Self {
        Self {
            text: snippet.text,
            matched_ranges: snippet.matched_ranges.into_iter().map(Into::into).collect(),
            source: snippet.source,
        }
    }
}

impl From<SearchSnippetRange> for SearchResultSnippetRangeDto {
    fn from(range: SearchSnippetRange) -> Self {
        Self {
            start: range.start,
            end: range.end,
        }
    }
}

impl From<SearchResultTarget> for SearchResultTargetDto {
    fn from(target: SearchResultTarget) -> Self {
        match target {
            SearchResultTarget::HomeSection {
                surface,
                item_id,
                entity_kind,
            } => Self::HomeSection {
                surface,
                item_id,
                entity_kind,
            },
            SearchResultTarget::SpaceOverview {
                space_id,
                surface,
                item_id,
                entity_kind,
                file_id,
            } => Self::SpaceOverview {
                space_id,
                surface,
                item_id,
                entity_kind,
                file_id,
            },
            SearchResultTarget::ProjectSurface {
                space_id,
                source_project_id,
                surface,
                item_id,
                entity_kind,
                document_id,
                file_id,
            } => Self::ProjectSurface {
                space_id,
                source_project_id,
                surface,
                item_id,
                entity_kind,
                document_id,
                file_id,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_request_optionals_may_be_omitted_but_unknown_fields_are_rejected() {
        let query: QuerySearchRequestDto = serde_json::from_value(serde_json::json!({
            "query": "launch"
        }))
        .expect("query optionals should be omittable");
        assert_eq!(query.limit, None);
        assert_eq!(query.context, None);

        assert!(
            serde_json::from_value::<QuerySearchRequestDto>(serde_json::json!({
                "query": "launch",
                "workspaceId": "space-a"
            }))
            .is_err()
        );
    }
}
