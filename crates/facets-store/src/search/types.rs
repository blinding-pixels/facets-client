use crate::StoreError;

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentPlaintextRow {
    pub search_row_id: String,
    pub document_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: String,
    pub title: String,
    pub body: String,
    pub updated_at: Option<String>,
    pub document_version: Option<String>,
    pub projection_version: u64,
    pub generation: String,
    pub content_role: String,
    pub extraction_policy: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FileSearchRow {
    pub search_row_id: String,
    pub file_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub title: String,
    pub body: String,
    pub updated_at: Option<String>,
    pub projection_version: u64,
    pub generation: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileSearchRowCount {
    pub rows: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchMetadataRow {
    pub search_id: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
    pub title: String,
    pub body: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchIndexRowCount {
    pub metadata_rows: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchIndexQuery {
    pub text: String,
    pub limit: usize,
    pub context: Option<SearchIndexQueryContext>,
    pub readable_space_ids: Vec<facets_sync::SpaceId>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchIndexQueryContext {
    pub route_kind: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchSnippetRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchResultSnippet {
    pub text: String,
    pub matched_ranges: Vec<SearchSnippetRange>,
    pub source: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SearchIndexResultRow {
    pub search_id: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
    pub title: String,
    pub updated_at: Option<String>,
    pub snippet: Option<SearchResultSnippet>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleDocumentSearchTarget {
    pub binding: crate::StoredSurfaceBinding,
    pub head_sequence: u64,
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait DocumentSearchStore: Send {
    fn plan_document_search_parts(
        &mut self,
        prepared: &super::PreparedDocumentSearchRow,
    ) -> Result<super::DocumentSearchPartPlan, StoreError>;

    fn apply_document_search_part_batch(
        &mut self,
        prepared: &super::PreparedDocumentSearchRow,
        batch: &super::DocumentSearchPartBatch,
    ) -> Result<(), StoreError>;

    fn finish_document_search_row(
        &mut self,
        prepared: &super::PreparedDocumentSearchRow,
    ) -> Result<bool, StoreError>;

    fn load_document_plaintext_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<DocumentPlaintextRow>, StoreError>;

    fn load_stale_document_search_targets(
        &mut self,
    ) -> Result<Vec<StaleDocumentSearchTarget>, StoreError>;
}
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait FileSearchStore: Send {
    fn upsert_file_search_row(
        &mut self,
        row: FileSearchRow,
    ) -> Result<FileSearchRowCount, StoreError>;

    fn replace_file_search_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError>;

    fn replace_file_search_rows_for_file(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        file_id: &str,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError>;

    fn delete_file_search_rows_for_file_scope(
        &mut self,
        file_id: &str,
        scope_id: & facets_sync :: ScopeId,
    ) -> Result<FileSearchRowCount, StoreError>;

    fn load_file_search_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<FileSearchRow>, StoreError>;
}
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SearchIndexStore: Send {
    fn replace_space_operational_search_metadata_rows(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, StoreError>;

    fn replace_search_metadata_rows(
        &mut self,
        metadata_rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, StoreError>;

    fn load_search_space_ids(&mut self) -> Result<Vec<facets_sync::SpaceId>, StoreError>;

    fn query_search_index(
        &mut self,
        query: SearchIndexQuery,
    ) -> Result<Vec<SearchIndexResultRow>, StoreError>;
}
}
