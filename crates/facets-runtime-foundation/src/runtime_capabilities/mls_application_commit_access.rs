use crate::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
pub trait RuntimeMlsApplicationCommitAccess {
    fn commit_generic_openmls_sync_application(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError>;
    fn commit_openmls_sync_application_without_effect(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError>;
}
