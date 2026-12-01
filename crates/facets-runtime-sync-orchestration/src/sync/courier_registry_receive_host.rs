pub trait CourierRegistryReceiveHost:
    facets_runtime_foundation::RuntimeMlsApplicationCommitAccess
{
    type DocumentPageParts;
    fn refuse_native_row_from_removed_device(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
    ) -> Result<(), facets_store::StoreError>;
}
