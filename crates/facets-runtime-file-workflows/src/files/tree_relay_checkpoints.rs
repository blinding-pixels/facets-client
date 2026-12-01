use crate::files::{FilesRuntimeHost, RuntimeFiles};
use std::collections::BTreeSet;

use facets_store::NewFileTreeSnapshot;

use crate::{FilesRuntimeError, RuntimeStoreAccessError};

use super::FilesRuntime;

const FILE_TREE_CHECKPOINT_INTERVAL: u64 = 256;
const FILE_TREE_CHECKPOINT_ACTOR_ID: &str = "files-tree-checkpoint";

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn record_files_tree_checkpoints_after_native_settlement(
        &self,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.files
            .record_file_tree_checkpoints(
                &authority.space_id,
                &authority.scope_id,
                &authority.stream_id,
            )
            .map_err(super::files_runtime_error_to_store_access)
    }
}

impl FilesRuntime {
    fn record_file_tree_checkpoints(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        native_lane_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        let (accepted_cursor, operations) = {
            let mut store = self.store.files_store_handle_lock()?;
            let Some(accepted_cursor) =
                store.load_sync_accepted_cursor_sequence(scope_id, native_lane_id)?
            else {
                return Ok(());
            };
            (
                accepted_cursor,
                store.list_file_tree_operations(space_id, &stream_id)?,
            )
        };
        let confirmed = self.load_confirmed_file_tree_topology(space_id, &stream_id)?;
        let start = confirmed
            .as_ref()
            .map_or(0, |topology| topology.cut.counter());
        let Some(checkpoint) = operations
            .iter()
            .filter_map(|operation| operation.relay_sequence)
            .filter(|relay_sequence| *relay_sequence > start)
            .map(|relay_sequence| relay_sequence.div_ceil(FILE_TREE_CHECKPOINT_INTERVAL))
            .filter_map(|window| window.checked_mul(FILE_TREE_CHECKPOINT_INTERVAL))
            .filter(|checkpoint| {
                *checkpoint <= accepted_cursor
                    && checkpoint - FILE_TREE_CHECKPOINT_INTERVAL >= start
            })
            .max()
        else {
            return Ok(());
        };
        if self
            .store
            .files_store_handle_lock()?
            .load_native_receive_epoch_at(scope_id, native_lane_id, checkpoint)?
            .is_none()
        {
            return Ok(());
        }
        let covered = operations
            .into_iter()
            .filter(|operation| {
                operation
                    .relay_sequence
                    .is_some_and(|relay_sequence| relay_sequence <= checkpoint)
            })
            .collect::<Vec<_>>();
        let folded = self.fold_file_tree_operations(
            space_id,
            &stream_id,
            scope_id,
            FILE_TREE_CHECKPOINT_ACTOR_ID,
            &covered,
            confirmed,
        )?;
        let topology = folded.tree.confirmed_baseline(
            facets_files_tree::FacetsTimestamp::new(
                super::tree::facets_actor_id(FILE_TREE_CHECKPOINT_ACTOR_ID)?,
                checkpoint,
            )
            .map_err(super::tree::file_tree_error)?,
        );
        let retained = super::tree_manifest_projection::confirmed_file_tree_witnesses(
            &covered,
            &topology,
            &folded.files_index.excluded_operation_ids,
        )?
        .into_iter()
        .map(|operation| operation.operation_id)
        .collect::<BTreeSet<_>>();
        self.store
            .files_store_handle_lock()?
            .compact_file_tree_at_checkpoint(
                NewFileTreeSnapshot {
                    space_id: space_id.clone(),
                    stream_id,
                    relay_sequence: checkpoint,
                    confirmed_state:
                        super::tree_baseline_content::encode_confirmed_file_tree_state(
                            checkpoint, topology,
                        )?,
                },
                &retained,
            )?;
        Ok(())
    }
}
