use crate::SpaceDeletionReport;
use crate::StoreError;

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SpaceDeletionStore: Send {
    fn delete_space_local_authority_graph(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        mutation: Option<&crate::NewShellMutationLedgerEntry>,
    ) -> Result<SpaceDeletionReport, StoreError>;
}
}
