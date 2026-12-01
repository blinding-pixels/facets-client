use facets_store::StoreError;

use crate::{FileAuthorityContext, FilesRuntime, FilesRuntimeError};

use super::tree_baseline_content::encode_file_tree_join_state;

impl FilesRuntime {
    pub(crate) fn live_file_baseline_content_keys(
        &self,
        live_files: &[facets_store::NewRemoteFilesIndexProjection],
    ) -> Result<Vec<super::file_content_key_carriage::CarriedBaselineKey>, FilesRuntimeError> {
        let mut content_keys = Vec::new();
        for projection in live_files {
            if let Some(content_key) = self.load_file_content_key(
                &projection.manifest.file_id,
                &projection.manifest.revision_id,
            )? {
                content_keys.push(super::file_content_key_carriage::CarriedBaselineKey {
                    file_id: projection.manifest.file_id.clone(),
                    revision_id: projection.manifest.revision_id.clone(),
                    content_key,
                });
            }
        }
        Ok(content_keys)
    }

    pub(super) fn prepare_files_join_state_content(
        &self,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
        frozen_native_relay_sequence: u64,
    ) -> Result<Vec<u8>, FilesRuntimeError> {
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        let scope_id = context.grant().scope_id.clone();
        let local_actor_id = context.grant().device_id.clone();
        let confirmed = self.load_confirmed_file_tree_topology(space_id, &stream_id)?;
        if confirmed
            .as_ref()
            .is_some_and(|topology| topology.cut.counter() > frozen_native_relay_sequence)
        {
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ));
        }
        let operations = self
            .store
            .files_store_handle_lock()?
            .list_file_tree_operations(space_id, &stream_id)?
            .into_iter()
            .filter(|operation| {
                operation
                    .relay_sequence
                    .is_some_and(|relay_sequence| relay_sequence <= frozen_native_relay_sequence)
            })
            .collect::<Vec<_>>();
        let folded = self.fold_file_tree_operations(
            space_id,
            &stream_id,
            &scope_id,
            &local_actor_id,
            &operations,
            confirmed,
        )?;
        let (topology, witnesses) = if frozen_native_relay_sequence == 0 {
            (None, Vec::new())
        } else {
            let topology = folded.tree.confirmed_baseline(
                facets_files_tree::FacetsTimestamp::new(
                    super::tree::facets_actor_id(&local_actor_id)?,
                    frozen_native_relay_sequence,
                )
                .map_err(super::tree::file_tree_error)?,
            );
            let witnesses = super::tree_manifest_projection::confirmed_file_tree_witnesses(
                &operations,
                &topology,
                &folded.files_index.excluded_operation_ids,
            )?;
            (Some(topology), witnesses)
        };
        let content_keys = self.live_file_baseline_content_keys(&folded.files_index.active)?;
        Ok(encode_file_tree_join_state(
            frozen_native_relay_sequence,
            topology,
            &witnesses,
            &content_keys,
        )?)
    }
}
