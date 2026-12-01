use facets_store::StoreError;

use crate::FilesRuntimeError;

use super::{tree_manifest_projection::operation_has_matching_permanent_delete, FilesRuntime};

pub(super) enum PreparedPermanentFileDeleteProjection {
    AlreadyProjected,
    Pending {
        space_id: facets_sync::SpaceId,
        file_id: String,
        revision_id: String,
        display_name: String,
    },
}

impl PreparedPermanentFileDeleteProjection {
    pub(super) fn pending_details(&self) -> Option<(&str, &str, &str, &str)> {
        match self {
            Self::AlreadyProjected => None,
            Self::Pending {
                space_id,
                file_id,
                revision_id,
                display_name,
            } => Some((space_id, file_id, revision_id, display_name)),
        }
    }
}

impl FilesRuntime {
    pub(super) fn file_tree_space_id_for_scope(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<facets_sync::SpaceId, FilesRuntimeError> {
        let matching_space_ids = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .list_space_authority_records()?
            .into_iter()
            .filter(|authority| authority.sync_scope_id == *scope_id)
            .map(|authority| authority.space_id)
            .collect::<Vec<_>>();
        match matching_space_ids.as_slice() {
            [space_id] => Ok(space_id.clone()),
            _ => Err(FilesRuntimeError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            )),
        }
    }

    pub(super) fn prepare_permanent_file_delete_projection(
        &self,
        file_id: &str,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PreparedPermanentFileDeleteProjection, FilesRuntimeError> {
        let Some(manifest) = self.load_file_manifest_row(file_id)? else {
            let stream_id = facets_sync::files_tree_stream_id(space_id);
            let operations = self
                .store
                .files_store_handle_lock()
                .map_err(|error| {
                    self.store.diagnostics().record_store_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                })?
                .list_file_tree_operations(space_id, &stream_id)?;
            for operation in &operations {
                if operation_has_matching_permanent_delete(operation, file_id, revision_id)? {
                    return Ok(PreparedPermanentFileDeleteProjection::AlreadyProjected);
                }
            }
            return Err(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PREPARE_PERMANENT_FILE_DELETE_PROJECTION_1));
        };
        if manifest.revision_id != revision_id
            || manifest.scope_id != *scope_id
            || manifest.space_id != *space_id
        {
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ));
        }
        Ok(PreparedPermanentFileDeleteProjection::Pending {
            space_id: manifest.space_id,
            file_id: manifest.file_id,
            revision_id: revision_id.to_string(),
            display_name: manifest.display_name,
        })
    }
}
