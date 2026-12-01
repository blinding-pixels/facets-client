use crate::FilesRuntimeError;
use facets_store::StoredFileFolderNode;

use super::FilesRuntime;

impl FilesRuntime {
    pub(crate) fn load_space_file_root_folder(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<StoredFileFolderNode, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_file_root_folder_node_for_space(space_id)?
            .ok_or({
                FilesRuntimeError::Store(
                    facets_store::StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                )
            })
    }
}
