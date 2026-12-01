mod document_search_parts;
mod document_search_text;
mod load;
mod query;
mod types;
mod validation;
mod write;

#[cfg(any(test, feature = "test-support"))]
pub use document_search_parts::index_document_plaintext_row_for_test;
pub(crate) use document_search_parts::*;
pub use document_search_parts::{
    DocumentSearchPartBatch, DocumentSearchPartPlan, PreparedDocumentSearchRow,
};
pub use document_search_text::{document_search_text_in_ydoc_state, DocumentSearchText};
pub(crate) use types::SearchSnippetRange;
pub use types::{
    DocumentPlaintextRow, DocumentSearchStore, FileSearchRow, FileSearchRowCount, FileSearchStore,
    SearchIndexQuery, SearchIndexQueryContext, SearchIndexResultRow, SearchIndexRowCount,
    SearchIndexStore, SearchMetadataRow, SearchResultSnippet, StaleDocumentSearchTarget,
};

pub(crate) use load::*;
pub(crate) use query::*;
pub(crate) use validation::*;
pub(crate) use write::*;
