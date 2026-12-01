use facets_store::AddDraft;

use crate::{FacetsRuntime, RuntimeStoreAccessError};

impl FacetsRuntime {
    pub fn add_draft(&self) -> Result<Option<AddDraft>, RuntimeStoreAccessError> {
        self.in_open_local_store(|store| store.add_draft())
    }

    pub fn save_add_draft(&self, draft: Option<AddDraft>) -> Result<(), RuntimeStoreAccessError> {
        self.in_open_local_store(|store| store.save_add_draft(draft))
    }
}
