#[path = "search/search_index_projection.rs"]
mod search_index_projection;

pub use search_index_projection::DocumentSearchReindexReport;
pub use search_index_projection::DocumentSearchReindexSchedule;

pub struct RuntimeSearch<'a, H: SearchRuntimeHost + ?Sized> {
    document_search_reindex: &'a DocumentSearchReindexSchedule,
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: SearchRuntimeHost + ?Sized> RuntimeSearch<'a, H> {
    pub fn new(
        document_search_reindex: &'a DocumentSearchReindexSchedule,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            document_search_reindex,
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

use facets_store::{StoreError, StoredOpaqueUpdate};
use facets_sync::{ScopeId, SpaceId};

use crate::QuerySpacesReadModelResponse;
use crate::RuntimeStoreAccessError;

use crate::runtime_capabilities::RuntimeSpaceAccess;

pub trait SearchRuntimeHost: RuntimeSpaceAccess {
    fn search_source_project_id_from_binding(
        &self,
        scope_id: &ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String>;

    fn search_space_file_row_id(&self, space_id: &str, file_id: &str) -> String;

    fn replay_opaque_updates(
        &self,
        scope_id: &ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError>;

    fn ensure_project_document_baseline_ready(
        &self,
        space_id: &SpaceId,
    ) -> Result<(), RuntimeStoreAccessError>;

    fn load_spaces_read_model(
        &self,
    ) -> Result<QuerySpacesReadModelResponse, RuntimeStoreAccessError>;
}

pub const DEFAULT_SEARCH_LIMIT: usize = 25;
pub const MAX_SEARCH_LIMIT: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuerySearchRequest {
    pub query: String,
    pub limit: usize,
    pub context: Option<SearchQueryContext>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReplaceSpaceOperationalSearchRowsRequest {
    pub space_id: facets_sync::SpaceId,
    pub rows: Vec<facets_store::SearchMetadataRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQueryContext {
    pub route_kind: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
}

impl From<SearchQueryContext> for facets_store::SearchIndexQueryContext {
    fn from(context: SearchQueryContext) -> Self {
        Self {
            route_kind: context.route_kind,
            space_id: context.space_id,
            source_project_id: context.source_project_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchResultTarget {
    HomeSection {
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
    },
    SpaceOverview {
        space_id: facets_sync::SpaceId,
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
        file_id: Option<String>,
    },
    ProjectSurface {
        space_id: facets_sync::SpaceId,
        source_project_id: String,
        surface: String,
        item_id: Option<String>,
        entity_kind: Option<String>,
        document_id: Option<String>,
        file_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchSnippetRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResultSnippet {
    pub text: String,
    pub matched_ranges: Vec<SearchSnippetRange>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub snippet: Option<SearchResultSnippet>,
    pub target: SearchResultTarget,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
}

use std::collections::BTreeMap;

use facets_runtime_foundation::SyncGateRefusal;
use facets_store::{SearchIndexQuery, SearchIndexResultRow, SyncGateReason};

use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;

impl<H: crate::search::SearchRuntimeHost + ?Sized> crate::search::RuntimeSearch<'_, H> {
    pub fn query_search(
        &self,
        request: QuerySearchRequest,
    ) -> Result<Vec<SearchResult>, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;

        let query = request.query.trim();
        if query.is_empty() {
            return Ok(vec![]);
        }

        let mut readable_spaces = BTreeMap::new();
        let mut metadata_rows = Vec::new();
        for row in self.build_search_metadata_rows()? {
            if self.search_row_space_is_readable(&mut readable_spaces, row.space_id.as_ref())? {
                metadata_rows.push(row);
            }
        }
        self.replace_search_rows(metadata_rows)?;
        let indexed_space_ids = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_search_space_ids()
            .map_err(RuntimeStoreAccessError::from)?;
        for space_id in &indexed_space_ids {
            self.search_row_space_is_readable(&mut readable_spaces, Some(space_id))?;
        }
        let readable_space_ids = readable_spaces
            .into_iter()
            .filter_map(|(space_id, readable)| readable.then_some(space_id))
            .collect::<Vec<_>>();

        let result_rows = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let rows = store
                .query_search_index(SearchIndexQuery {
                    text: query.to_string(),
                    limit: normalize_limit(request.limit),
                    context: request.context.map(Into::into),
                    readable_space_ids,
                })
                .map_err(RuntimeStoreAccessError::from)?;
            let mut missing_project_link = Vec::with_capacity(rows.len());
            for row in &rows {
                missing_project_link.push(match (&row.space_id, &row.source_project_id) {
                    (Some(space_id), Some(project_id)) => !store
                        .load_host_project_structure_record(project_id)
                        .map_err(RuntimeStoreAccessError::from)?
                        .is_some_and(|project| {
                            project.is_accessible && project.space_id.as_str() == space_id.as_str()
                        }),
                    _ => false,
                });
            }
            let mut shown_file_ids = rows
                .iter()
                .zip(&missing_project_link)
                .filter(|(row, missing)| row.entity_kind == "file" && !**missing)
                .map(|(row, _)| row.entity_id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            rows.into_iter()
                .zip(missing_project_link)
                .filter_map(|(mut row, missing)| {
                    if !missing {
                        return Some(row);
                    }
                    if row.entity_kind == "document" {
                        return None;
                    }
                    row.source_project_id = None;
                    if row.entity_kind != "file" {
                        return Some(row);
                    }
                    if let Some(space_id) = &row.space_id {
                        row.search_id =
                            self.host.search_space_file_row_id(space_id, &row.entity_id);
                    }
                    shown_file_ids.insert(row.entity_id.clone()).then_some(row)
                })
                .collect::<Vec<_>>()
        };

        let mut returned_spaces = BTreeMap::new();
        let mut results = Vec::with_capacity(result_rows.len());
        for row in result_rows {
            if self.search_row_space_is_readable(&mut returned_spaces, row.space_id.as_ref())? {
                results.push(map_search_result_row(row));
            }
        }

        Ok(results)
    }

    fn search_row_space_is_readable(
        &self,
        decided: &mut BTreeMap<SpaceId, bool>,
        space_id: Option<&SpaceId>,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let Some(space_id) = space_id else {
            return Ok(true);
        };
        if let Some(readable) = decided.get(space_id) {
            return Ok(*readable);
        }
        let readable = match self.host.authorize_local_binding_scope(space_id) {
            Ok(()) => true,
            Err(error) if search_space_access_refused(&error) => false,
            Err(RuntimeStoreAccessError::SyncGateFailed { .. })
                if self
                    .host
                    .current_local_space_read_grant(space_id)
                    .is_ok_and(|grant| {
                        grant.access_kind != LocalSpaceReadAccessKind::ActiveMember
                    }) =>
            {
                false
            }
            Err(error) => return Err(error),
        };
        decided.insert(space_id.clone(), readable);
        Ok(readable)
    }
}

fn search_space_access_refused(error: &RuntimeStoreAccessError) -> bool {
    matches!(
        error,
        RuntimeStoreAccessError::SyncGateFailed {
            reason: SyncGateRefusal::SpaceGrantRequired
                | SyncGateRefusal::GrantRevoked
                | SyncGateRefusal::MemberRevoked
                | SyncGateRefusal::DeviceRevoked
                | SyncGateRefusal::Store(
                    SyncGateReason::SpaceClosed | SyncGateReason::SpaceClosing,
                    ..
                ),
            ..
        }
    )
}

fn normalize_limit(limit: usize) -> usize {
    if limit == 0 {
        DEFAULT_SEARCH_LIMIT
    } else {
        limit.clamp(1, MAX_SEARCH_LIMIT)
    }
}

fn map_search_result_row(row: SearchIndexResultRow) -> SearchResult {
    let kind = row.entity_kind.clone();
    let subtitle = Some(search_subtitle(&kind));
    let target = search_target(&row);
    SearchResult {
        id: row.search_id,
        kind,
        title: row.title,
        subtitle,
        snippet: row.snippet.map(map_snippet),
        target,
        space_id: row.space_id,
        source_project_id: row.source_project_id,
    }
}

fn map_snippet(snippet: facets_store::SearchResultSnippet) -> SearchResultSnippet {
    SearchResultSnippet {
        text: snippet.text,
        matched_ranges: snippet
            .matched_ranges
            .into_iter()
            .map(|range| SearchSnippetRange {
                start: range.start,
                end: range.end,
            })
            .collect(),
        source: snippet.source,
    }
}

fn search_target(row: &SearchIndexResultRow) -> SearchResultTarget {
    match row.entity_kind.as_str() {
        "space" => row
            .space_id
            .as_ref()
            .map(|space_id| SearchResultTarget::SpaceOverview {
                space_id: space_id.clone(),
                surface: "hub".to_string(),
                item_id: None,
                entity_kind: None,
                file_id: None,
            })
            .unwrap_or_else(|| home_target("hub")),
        "project" => match (row.space_id.as_ref(), row.source_project_id.as_ref()) {
            (Some(space_id), Some(source_project_id)) => SearchResultTarget::ProjectSurface {
                space_id: space_id.clone(),
                source_project_id: source_project_id.clone(),
                surface: "project-hub".to_string(),
                item_id: None,
                entity_kind: None,
                document_id: None,
                file_id: None,
            },
            _ => home_target("hub"),
        },
        "task" => scoped_surface_target(row, "tasks"),
        "event" => scoped_surface_target(row, "calendar"),
        "reminder" => scoped_surface_target(row, "reminders"),
        "thought" => home_target("hub"),
        "document" => match (row.space_id.as_ref(), row.source_project_id.as_ref()) {
            (Some(space_id), Some(source_project_id)) => SearchResultTarget::ProjectSurface {
                space_id: space_id.clone(),
                source_project_id: source_project_id.clone(),
                surface: "documents".to_string(),
                item_id: None,
                entity_kind: None,
                document_id: Some(row.entity_id.clone()),
                file_id: None,
            },
            _ => home_target("hub"),
        },
        "file" => match (row.space_id.as_ref(), row.source_project_id.as_ref()) {
            (Some(space_id), Some(source_project_id)) => SearchResultTarget::ProjectSurface {
                space_id: space_id.clone(),
                source_project_id: source_project_id.clone(),
                surface: "files".to_string(),
                item_id: None,
                entity_kind: None,
                document_id: None,
                file_id: Some(row.entity_id.clone()),
            },
            (Some(space_id), None) => SearchResultTarget::SpaceOverview {
                space_id: space_id.clone(),
                surface: "files".to_string(),
                item_id: None,
                entity_kind: None,
                file_id: Some(row.entity_id.clone()),
            },
            _ => home_target("hub"),
        },
        _ => home_target("hub"),
    }
}

fn scoped_surface_target(row: &SearchIndexResultRow, surface: &str) -> SearchResultTarget {
    match (row.space_id.as_ref(), row.source_project_id.as_ref()) {
        (Some(space_id), Some(source_project_id)) => SearchResultTarget::ProjectSurface {
            space_id: space_id.clone(),
            source_project_id: source_project_id.clone(),
            surface: surface.to_string(),
            item_id: Some(row.entity_id.clone()),
            entity_kind: Some(row.entity_kind.clone()),
            document_id: None,
            file_id: None,
        },
        (Some(space_id), None) => SearchResultTarget::SpaceOverview {
            space_id: space_id.clone(),
            surface: surface.to_string(),
            item_id: Some(row.entity_id.clone()),
            entity_kind: Some(row.entity_kind.clone()),
            file_id: None,
        },
        _ => SearchResultTarget::HomeSection {
            surface: surface.to_string(),
            item_id: Some(row.entity_id.clone()),
            entity_kind: Some(row.entity_kind.clone()),
        },
    }
}

fn home_target(surface: &str) -> SearchResultTarget {
    SearchResultTarget::HomeSection {
        surface: surface.to_string(),
        item_id: None,
        entity_kind: None,
    }
}

fn search_subtitle(entity_kind: &str) -> String {
    match entity_kind {
        "space" => "Space",
        "project" => "Project",
        "task" => "Task",
        "event" => "Calendar event",
        "reminder" => "Reminder",
        "thought" => "Quick thought",
        "document" => "Document",
        "file" => "File",
        _ => "Result",
    }
    .to_string()
}
