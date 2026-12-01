use crate::{
    FileTreeOperationSyncPublishCancellation, NewFileTreeBaselineAdoption,
    NewFileTreeFileNodeMapping, NewFileTreeNode, NewFileTreeOperation, NewFileTreeSnapshot,
    StoredFileTreeFileNodeMapping, StoredFileTreeNode, StoredFileTreeOperation,
    StoredFileTreeSnapshot, UnpublishedPermanentFileDeleteDiscard,
};
use crate::{NewOpaqueUpdate, NewSyncOutboxItem, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait FilesTreeStore: Send {
    fn adopt_join_bundle_file_tree_baseline(
        &mut self,
        adoption: NewFileTreeBaselineAdoption,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError>;

    fn commit_received_mls_file_tree_operation(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
        operation: NewFileTreeOperation,
        content_key: Option<crate::NewFileContentKey>,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError>;

    fn append_file_tree_operation_with_sync_publish(
        &mut self,
        operation: NewFileTreeOperation,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        basis: crate::FileTreeWriteBasis,
    ) -> Result<crate::FileTreeCommit<StoredFileTreeOperation>, StoreError>;

    fn load_file_tree_write_basis(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        stream_id: &str,
    ) -> Result<crate::FileTreeWriteBasis, StoreError>;

    fn cancel_claimed_file_tree_operation_sync_publish(
        &mut self,
        cancellation: FileTreeOperationSyncPublishCancellation,
    ) -> Result<crate::FileTreeCommit<bool>, StoreError>;

    fn discard_unpublished_permanent_file_delete(
        &mut self,
        discard: UnpublishedPermanentFileDeleteDiscard,
    ) -> Result<bool, StoreError>;

    fn list_file_tree_operations(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        stream_id: &str,
    ) -> Result<Vec<StoredFileTreeOperation>, StoreError>;

    fn save_file_tree_snapshot(
        &mut self,
        snapshot: NewFileTreeSnapshot,
    ) -> Result<StoredFileTreeSnapshot, StoreError>;

    fn compact_file_tree_at_checkpoint(
        &mut self,
        snapshot: NewFileTreeSnapshot,
        retained_operation_ids: &std::collections::BTreeSet<String>,
    ) -> Result<StoredFileTreeSnapshot, StoreError>;

    fn load_latest_file_tree_snapshot(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        stream_id: &str,
    ) -> Result<Option<StoredFileTreeSnapshot>, StoreError>;

    fn upsert_projected_file_tree_node(
        &mut self,
        node: NewFileTreeNode,
    ) -> Result<StoredFileTreeNode, StoreError>;

    fn upsert_projected_file_tree_file_node_mapping(
        &mut self,
        mapping: NewFileTreeFileNodeMapping,
    ) -> Result<StoredFileTreeFileNodeMapping, StoreError>;

    fn load_file_tree_node_for_file(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        file_id: &str,
    ) -> Result<Option<StoredFileTreeFileNodeMapping>, StoreError>;

    fn list_file_tree_nodes(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredFileTreeNode>, StoreError>;

    fn load_file_tree_projection_source(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        stream_id: &str,
    ) -> Result<crate::FileTreeProjectionSource, StoreError>;

    fn replace_file_tree_projection_at_revision(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        stream_id: &str,
        operations_revision: i64,
        files_index: &[crate::NewRemoteFilesIndexProjection],
        projected_nodes: Vec<NewFileTreeNode>,
        file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
        retained_node_ids: &[String],
    ) -> Result<bool, StoreError>;
}
}
