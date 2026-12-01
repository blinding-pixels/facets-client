use crate::{AddDraft, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait AddDraftStore: Send {
    fn add_draft(&mut self) -> Result<Option<AddDraft>, StoreError>;

    fn save_add_draft(&mut self, draft: Option<AddDraft>) -> Result<(), StoreError>;
}
}
