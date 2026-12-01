use crate::{
    DerivedStructureSnapshotPublicationSource, NewHostProjectStructureRecord,
    NewHostSpaceStructureRecord, StoredHostProjectStructureRecord, StoredHostSpaceStructureRecord,
};
use crate::{
    NewFileFolderNode, NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceGrantRecord,
    NewSpaceMemberAuthorityRecord, NewSyncAuthorityState, NewSyncKeyingEpoch, NewSyncOutboxItem,
    StoreError, StoredOpaqueUpdate, StoredSyncOutboxItem,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SpaceProjectStructureStore: Send {
    fn load_join_bundle_structure_source(
        &mut self,
        vault_id: &str,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<DerivedStructureSnapshotPublicationSource>, StoreError>;

    fn load_installed_structure_snapshot(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
    ) -> Result<Option<crate::StructureSnapshotV2>, StoreError>;

    fn load_structure_publication_fold(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
    ) -> Result<crate::StructurePublicationFold, StoreError>;

    fn create_host_space_structure_with_authority_records(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError>;

    fn create_host_space_structure_with_authority_and_sync_records(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
        sync_keying_epoch: NewSyncKeyingEpoch,
        sync_authority: NewSyncAuthorityState,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError>;

    #[allow(
        clippy::too_many_arguments,
        reason = "one atomic store write takes every host-space authority row it persists"
    )]
    fn create_host_space_structure_with_authority_and_space_grant(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
        space_grant: NewSpaceGrantRecord,
        sync_keying_epoch: NewSyncKeyingEpoch,
        sync_authority: NewSyncAuthorityState,
        initial_control_outbox: NewSyncOutboxItem,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError>;

    fn upsert_host_space_structure_record(
        &mut self,
        record: NewHostSpaceStructureRecord,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError>;

    fn load_host_space_structure_record(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<StoredHostSpaceStructureRecord>, StoreError>;

    fn list_visible_host_space_structure_records(
        &mut self,
    ) -> Result<Vec<StoredHostSpaceStructureRecord>, StoreError>;

    fn upsert_host_project_structure_record(
        &mut self,
        record: NewHostProjectStructureRecord,
    ) -> Result<StoredHostProjectStructureRecord, StoreError>;

    fn upsert_host_project_structure_record_and_sync_outbox_item(
        &mut self,
        record: NewHostProjectStructureRecord,
        update: crate::NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredHostProjectStructureRecord,
            StoredOpaqueUpdate,
            StoredSyncOutboxItem,
        ),
        StoreError,
    >;

    fn upsert_host_space_project_structure_records_and_append_update(
        &mut self,
        parent_structure: NewHostSpaceStructureRecord,
        child_structure: NewHostProjectStructureRecord,
        update: crate::NewOpaqueUpdate,
    ) -> Result<
        (
            StoredHostSpaceStructureRecord,
            StoredHostProjectStructureRecord,
            StoredOpaqueUpdate,
        ),
        StoreError,
    >;

    fn commit_received_mls_space_project_structure_records(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
        parent_structure: NewHostSpaceStructureRecord,
        child_structure: NewHostProjectStructureRecord,
        update: crate::NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError>;

    fn install_join_bundle_structure(
        &mut self,
        install: crate::JoinBundleStructureInstall,
    ) -> Result<crate::DocumentJoinBundleInstallOutcome, StoreError>;

    fn load_host_project_structure_record(
        &mut self,
        project_id: &str,
    ) -> Result<Option<StoredHostProjectStructureRecord>, StoreError>;

    fn list_host_project_structure_records(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError>;

    fn reorder_host_project_structure_records(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        ordered_project_ids: &[String],
    ) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError>;

    fn list_capture_spaces_most_recent_first(&mut self) -> Result<Vec<String>, StoreError>;

    fn record_capture_into_space(&mut self, space_id: & facets_sync :: SpaceId) -> Result<(), StoreError>;
}
}
