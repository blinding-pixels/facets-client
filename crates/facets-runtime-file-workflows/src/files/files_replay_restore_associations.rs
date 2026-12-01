use crate::{FileAuthorityContext, FilesAuthorityError, FilesRuntimeError};
use std::collections::BTreeSet;

use facets_store::{NewFileProjectAssociation, StoreError};

use super::{
    tree_manifest_projection::{ensure_current_files_index_entry, FilesIndexEntryV1},
    FilesRuntime,
};

enum FileManifestProjectAssociationUpdate<'a> {
    Add(&'a str),
    Remove(&'a str),
}

impl FilesRuntime {
    pub(crate) fn load_replayed_files_mutation_generation(
        &self,
        request: &facets_store::ShellMutationRequest,
    ) -> Result<Option<u64>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_replayed_files_mutation_generation(request)
            .map_err(FilesRuntimeError::from)
    }

    pub fn load_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
    ) -> Result<Option<String>, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_restored_file_id(space_id, restore_identity)
            .map_err(FilesRuntimeError::from)
    }

    pub fn record_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
        file_id: String,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .record_restored_file_id(space_id, restore_identity, file_id)
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn record_files_mutation_entry(
        &self,
        entry: facets_store::NewShellMutationLedgerEntry,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .record_files_mutation_entry(entry)
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn validate_file_project_association_target(
        &self,
        context: &FileAuthorityContext,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
        action: crate::FileAction,
    ) -> Result<(), FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let manifest = self
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_VALIDATE_FILE_PROJECT_ASSOCIATION_TARGET_1))?;
        if manifest.space_id != *space_id {
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        ensure_context_matches_manifest(context, &manifest)?;
        self.ensure_file_action_permitted(file_id, action, context)?;
        let mut store = self.store.files_store_handle_lock()?;
        store.require_host_project_in_space(space_id, project_id)?;
        Ok(())
    }

    pub(super) fn prepare_file_project_association_add_projection(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        project_id: &str,
        projection: FilesIndexEntryV1,
    ) -> Result<FilesIndexEntryV1, FilesRuntimeError> {
        self.prepare_file_project_association_projection(
            space_id,
            file_id,
            projection,
            FileManifestProjectAssociationUpdate::Add(project_id),
        )
    }

    pub(super) fn prepare_file_project_association_remove_projection(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        project_id: &str,
        projection: FilesIndexEntryV1,
    ) -> Result<FilesIndexEntryV1, FilesRuntimeError> {
        self.prepare_file_project_association_projection(
            space_id,
            file_id,
            projection,
            FileManifestProjectAssociationUpdate::Remove(project_id),
        )
    }

    fn prepare_file_project_association_projection(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        mut projection: FilesIndexEntryV1,
        update: FileManifestProjectAssociationUpdate<'_>,
    ) -> Result<FilesIndexEntryV1, FilesRuntimeError> {
        ensure_current_files_index_entry(self, file_id, &projection)?;
        let manifest = self
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PREPARE_FILE_PROJECT_ASSOCIATION_PROJECTION_1))?;
        if manifest.space_id != *space_id {
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        match update {
            FileManifestProjectAssociationUpdate::Add(project_id) => {
                projection.project_ids.push(project_id.to_string());
                projection.project_ids.sort();
                projection.project_ids.dedup();
            }
            FileManifestProjectAssociationUpdate::Remove(project_id) => {
                projection.project_ids.retain(|stored| stored != project_id);
            }
        }
        Ok(projection)
    }
}

fn ensure_context_matches_space(
    context: &FileAuthorityContext,
    space_id: &facets_sync::SpaceId,
) -> Result<(), FilesRuntimeError> {
    if context.grant().space_id != *space_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

fn ensure_context_matches_manifest(
    context: &FileAuthorityContext,
    manifest: &facets_store::StoredFileManifestRow,
) -> Result<(), FilesRuntimeError> {
    if context.grant().space_id != manifest.space_id
        || context.grant().scope_id != manifest.scope_id
    {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

pub(super) fn project_associations_from_tree_manifest(
    space_id: &facets_sync::SpaceId,
    manifest: &FilesIndexEntryV1,
    associated_by: &str,
) -> Option<Vec<NewFileProjectAssociation>> {
    manifest
        .project_ids
        .iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|project_id| {
            let association = NewFileProjectAssociation {
                file_id: manifest.file_id.clone(),
                space_id: space_id.clone(),
                project_id: project_id.clone(),
                associated_by: associated_by.to_string(),
            };
            facets_store::validate_file_project_association(&association)
                .is_ok()
                .then_some(association)
        })
        .collect()
}
