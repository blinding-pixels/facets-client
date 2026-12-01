use facets_store::{StoreError, StoredOpaqueUpdate};
use facets_sync::{ScopeId, SpaceId};

use crate::search::{RuntimeSearch, SearchRuntimeHost};
use crate::spaces_read_model::QuerySpacesReadModelResponse;
use crate::FacetsRuntime;
use crate::RuntimeStoreAccessError;

impl FacetsRuntime {
    pub fn search(&self) -> RuntimeSearch<'_, Self> {
        RuntimeSearch::new(
            &self.document_search_reindex,
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            self,
        )
    }
}

impl SearchRuntimeHost for FacetsRuntime {
    fn search_source_project_id_from_binding(
        &self,
        scope_id: &ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String> {
        crate::spaces::projection_snapshots::source_project_id_from_binding(scope_id, binding)
    }

    fn search_space_file_row_id(&self, space_id: &str, file_id: &str) -> String {
        crate::files::space_file_search_row_id(space_id, file_id)
    }

    fn replay_opaque_updates(
        &self,
        scope_id: &ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
        self.replay_opaque_updates(scope_id, stream_id, after_sequence, limit)
    }

    fn ensure_project_document_baseline_ready(
        &self,
        space_id: &SpaceId,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.spaces()
            .ensure_project_document_baseline_ready(space_id)
    }

    fn load_spaces_read_model(
        &self,
    ) -> Result<QuerySpacesReadModelResponse, RuntimeStoreAccessError> {
        self.spaces_read_model().load_spaces_read_model()
    }
}
