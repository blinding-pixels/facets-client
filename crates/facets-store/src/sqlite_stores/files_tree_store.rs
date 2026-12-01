use crate::{
    append_file_tree_operation_with_sync_publish_to_connection,
    cancel_claimed_file_tree_operation_sync_publish_to_connection,
    discard_unpublished_permanent_file_delete_to_connection, list_file_tree_nodes_from_connection,
    list_file_tree_operations_from_connection, load_file_tree_node_for_file_from_connection,
    load_file_tree_projection_source_from_connection, load_file_tree_write_basis_from_connection,
    load_latest_file_tree_snapshot_from_connection,
    replace_file_tree_projection_at_revision_in_connection, save_file_tree_snapshot_to_connection,
    FileTreeOperationSyncPublishCancellation, FilesTreeStore, NewFileTreeBaselineAdoption,
    NewFileTreeFileNodeMapping, NewFileTreeNode, NewFileTreeOperation, NewFileTreeSnapshot,
    NewOpaqueUpdate, NewSyncOutboxItem, StoreError, StoredFileTreeFileNodeMapping,
    StoredFileTreeNode, StoredFileTreeOperation, StoredFileTreeSnapshot,
    UnpublishedPermanentFileDeleteDiscard,
};
use crate::{
    upsert_projected_file_tree_file_node_mapping_to_connection,
    upsert_projected_file_tree_node_to_connection,
};

use super::SqlcipherLocalUpdateStore;

impl FilesTreeStore for SqlcipherLocalUpdateStore {
    fn adopt_join_bundle_file_tree_baseline(
        &mut self,
        adoption: NewFileTreeBaselineAdoption,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::adopt_join_bundle_file_tree_baseline_to_connection(&mut self.connection, adoption)
    }

    fn commit_received_mls_file_tree_operation(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
        operation: NewFileTreeOperation,
        content_key: Option<crate::NewFileContentKey>,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_received_mls_file_tree_operation_to_connection(
            &mut self.connection,
            state,
            operation,
            content_key,
        )
    }

    fn append_file_tree_operation_with_sync_publish(
        &mut self,
        operation: NewFileTreeOperation,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        basis: crate::FileTreeWriteBasis,
    ) -> Result<crate::FileTreeCommit<StoredFileTreeOperation>, StoreError> {
        measure_store_call!();
        append_file_tree_operation_with_sync_publish_to_connection(
            &mut self.connection,
            operation,
            update,
            outbox_item,
            basis,
        )
    }

    fn load_file_tree_write_basis(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<crate::FileTreeWriteBasis, StoreError> {
        measure_store_call!();
        load_file_tree_write_basis_from_connection(&mut self.connection, space_id, stream_id)
    }

    fn cancel_claimed_file_tree_operation_sync_publish(
        &mut self,
        cancellation: FileTreeOperationSyncPublishCancellation,
    ) -> Result<crate::FileTreeCommit<bool>, StoreError> {
        measure_store_call!();
        cancel_claimed_file_tree_operation_sync_publish_to_connection(
            &mut self.connection,
            cancellation,
        )
    }

    fn discard_unpublished_permanent_file_delete(
        &mut self,
        discard: UnpublishedPermanentFileDeleteDiscard,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        discard_unpublished_permanent_file_delete_to_connection(&mut self.connection, discard)
    }

    fn list_file_tree_operations(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Vec<StoredFileTreeOperation>, StoreError> {
        measure_store_call!();
        list_file_tree_operations_from_connection(&self.connection, space_id, stream_id)
    }

    fn save_file_tree_snapshot(
        &mut self,
        snapshot: NewFileTreeSnapshot,
    ) -> Result<StoredFileTreeSnapshot, StoreError> {
        measure_store_call!();
        save_file_tree_snapshot_to_connection(&mut self.connection, snapshot)
    }

    fn compact_file_tree_at_checkpoint(
        &mut self,
        snapshot: NewFileTreeSnapshot,
        retained_operation_ids: &std::collections::BTreeSet<String>,
    ) -> Result<StoredFileTreeSnapshot, StoreError> {
        measure_store_call!();
        crate::compact_file_tree_at_checkpoint_to_connection(
            &mut self.connection,
            snapshot,
            retained_operation_ids,
        )
    }

    fn load_latest_file_tree_snapshot(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<StoredFileTreeSnapshot>, StoreError> {
        measure_store_call!();
        load_latest_file_tree_snapshot_from_connection(&self.connection, space_id, stream_id)
    }

    fn upsert_projected_file_tree_node(
        &mut self,
        node: NewFileTreeNode,
    ) -> Result<StoredFileTreeNode, StoreError> {
        measure_store_call!();
        upsert_projected_file_tree_node_to_connection(&mut self.connection, node)
    }

    fn upsert_projected_file_tree_file_node_mapping(
        &mut self,
        mapping: NewFileTreeFileNodeMapping,
    ) -> Result<StoredFileTreeFileNodeMapping, StoreError> {
        measure_store_call!();
        upsert_projected_file_tree_file_node_mapping_to_connection(&mut self.connection, mapping)
    }

    fn load_file_tree_node_for_file(
        &mut self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Option<StoredFileTreeFileNodeMapping>, StoreError> {
        measure_store_call!();
        load_file_tree_node_for_file_from_connection(&self.connection, space_id, file_id)
    }

    fn list_file_tree_nodes(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredFileTreeNode>, StoreError> {
        measure_store_call!();
        list_file_tree_nodes_from_connection(&self.connection, space_id)
    }

    fn load_file_tree_projection_source(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<crate::FileTreeProjectionSource, StoreError> {
        measure_store_call!();
        load_file_tree_projection_source_from_connection(&mut self.connection, space_id, stream_id)
    }

    fn replace_file_tree_projection_at_revision(
        &mut self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        operations_revision: i64,
        files_index: &[crate::NewRemoteFilesIndexProjection],
        projected_nodes: Vec<NewFileTreeNode>,
        file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
        retained_node_ids: &[String],
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        replace_file_tree_projection_at_revision_in_connection(
            &mut self.connection,
            space_id,
            stream_id,
            operations_revision,
            files_index,
            projected_nodes,
            file_node_mappings,
            retained_node_ids,
        )
    }
}
