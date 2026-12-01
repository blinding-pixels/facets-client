use crate::{
    DeleteAssociatedProjectSummary, DeleteConfirmationSummary, DeleteFilePermanentlyRequest,
    FileAuthorityContext, FilesRuntimeError, PrepareDeleteRequest,
};
use facets_store::{
    FileManifestTombstoneState, FileTreeAdmissionStatus, NewFileManifestTombstone,
    StoredFileManifestRow, StoredFileManifestTombstone, SyncOutboxLocalUpdatePublication,
    UnpublishedPermanentFileDeleteDiscard,
};

use super::{
    tree_manifest_projection::{
        build_files_index_entry, operation_has_matching_permanent_delete,
        permanent_delete_authorized_at_epoch,
    },
    FilesRuntime,
};

pub(super) enum PermanentDeletePublication {
    Unauthored,
    Awaiting,
    Published,
    Refused,
}

pub(super) struct PermanentDeleteCandidate {
    manifest: StoredFileManifestRow,
}

pub(super) struct AuthorizedPermanentDeleteCandidate {
    manifest: StoredFileManifestRow,
    encrypted_size_bytes: u64,
}

impl AuthorizedPermanentDeleteCandidate {
    pub(super) fn file_id(&self) -> &str {
        &self.manifest.file_id
    }
}

pub(super) struct PermanentDeleteConfirmationCandidate {
    request: PrepareDeleteRequest,
    manifest: StoredFileManifestRow,
}

pub(super) struct ExistingPermanentDeleteCandidate {
    tombstone: StoredFileManifestTombstone,
}

impl FilesRuntime {
    pub(super) fn permanent_delete_confirmation_candidate(
        &self,
        request: PrepareDeleteRequest,
    ) -> Result<PermanentDeleteConfirmationCandidate, FilesRuntimeError> {
        let manifest = self
            .load_file_manifest_row(&request.file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PERMANENT_DELETE_CONFIRMATION_CANDIDATE_1))?;
        if manifest.space_id != request.space_id {
            return Err(FilesRuntimeError::Store(
                facets_store::StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        Ok(PermanentDeleteConfirmationCandidate { request, manifest })
    }

    pub(super) fn complete_permanent_delete_confirmation(
        &self,
        candidate: PermanentDeleteConfirmationCandidate,
        context: &FileAuthorityContext,
    ) -> Result<DeleteConfirmationSummary, FilesRuntimeError> {
        let PermanentDeleteConfirmationCandidate { request, manifest } = candidate;
        let delete_allowed = match self.ensure_file_action_permitted(
            &manifest.file_id,
            crate::FileAction::DeletePermanently,
            context,
        ) {
            Ok(()) => true,
            Err(FilesRuntimeError::Authority(_)) => false,
            Err(error) => return Err(error),
        };
        let mut store = self.store.files_store_handle_lock().map_err(|error| {
            self.store.diagnostics().record_store_error_causes(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                &error,
            );
            {
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            }
        })?;
        let associations = store.list_file_project_associations(&request.file_id)?;
        let other_associated_projects = super::manifest_query::associated_project_summaries(
            &mut store,
            &request.space_id,
            &associations,
        )?
        .into_iter()
        .filter(|project| request.source_project_id.as_deref() != Some(project.project_id.as_str()))
        .map(|project| DeleteAssociatedProjectSummary {
            name: project.name,
            project_id: project.project_id,
        })
        .collect();
        drop(store);

        Ok(DeleteConfirmationSummary {
            file_id: manifest.file_id,
            space_id: manifest.space_id,
            display_name: manifest.display_name,
            other_associated_projects,
            used_in_documents: Vec::new(),
            delete_allowed,
        })
    }

    pub(super) fn existing_permanent_delete_candidate(
        &self,
        file_id: &str,
    ) -> Result<Option<ExistingPermanentDeleteCandidate>, FilesRuntimeError> {
        Ok(self
            .load_file_manifest_tombstone(file_id)?
            .map(|tombstone| ExistingPermanentDeleteCandidate { tombstone }))
    }

    pub(super) fn completed_permanent_delete_matches_context(
        &self,
        candidate: ExistingPermanentDeleteCandidate,
        request: &DeleteFilePermanentlyRequest,
        context: &FileAuthorityContext,
    ) -> Result<bool, FilesRuntimeError> {
        let tombstone = candidate.tombstone;
        Ok(self.load_file_manifest_row(&request.file_id)?.is_none()
            && matches!(
                tombstone.state,
                FileManifestTombstoneState::GcReady | FileManifestTombstoneState::DeleteCompleted
            )
            && tombstone.target.revision()?.scope_id == context.grant().scope_id
            && tombstone.reason == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON)
    }

    pub(super) fn permanent_delete_candidate(
        &self,
        file_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PermanentDeleteCandidate, FilesRuntimeError> {
        let manifest = self.load_file_manifest_row(file_id)?.ok_or({
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PERMANENT_DELETE_CANDIDATE_1,
            )
        })?;
        if manifest.space_id != *space_id {
            return Err(FilesRuntimeError::Store(
                facets_store::StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        Ok(PermanentDeleteCandidate { manifest })
    }

    pub(super) fn authorize_permanent_delete_candidate(
        &self,
        candidate: PermanentDeleteCandidate,
        context: &FileAuthorityContext,
    ) -> Result<AuthorizedPermanentDeleteCandidate, FilesRuntimeError> {
        let manifest = candidate.manifest;
        self.ensure_file_action_permitted(
            &manifest.file_id,
            crate::FileAction::DeletePermanently,
            context,
        )?;
        let projection = build_files_index_entry(self, &manifest.file_id)?;
        if projection.file_id != manifest.file_id || projection.revision_id != manifest.revision_id
        {
            return Err(FilesRuntimeError::Store(
                facets_store::StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        let encrypted_size_bytes =
            super::estimated_encrypted_file_size(projection.plaintext_size_bytes).ok_or({
                FilesRuntimeError::Store(
                    facets_store::StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                )
            })?;
        Ok(AuthorizedPermanentDeleteCandidate {
            manifest,
            encrypted_size_bytes,
        })
    }

    pub(super) fn record_permanent_delete_tombstone(
        &self,
        candidate: AuthorizedPermanentDeleteCandidate,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        let AuthorizedPermanentDeleteCandidate {
            manifest,
            encrypted_size_bytes,
        } = candidate;
        let transfer_gate = self.file_transfer_gate(&manifest.file_id)?;
        transfer_gate.request_upload_cancel();
        transfer_gate.operation.serialize(
            || -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
                match self.load_file_manifest_tombstone(&manifest.file_id)? {
                    Some(tombstone)
                        if tombstone.reason
                            == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON
                            && tombstone.state == FileManifestTombstoneState::DeletePending
                            && tombstone.target.revision()?.revision_id == manifest.revision_id
                            && tombstone.target.revision()?.scope_id == manifest.scope_id
                            && tombstone.target.revision()?.encrypted_size_bytes
                                == encrypted_size_bytes
                            && tombstone.target.revision()?.plaintext_size_bytes
                                == manifest.plaintext_size_bytes
                            && tombstone.target.revision()?.manifest_generation
                                == manifest.manifest_generation =>
                    {
                        Ok(tombstone)
                    }
                    Some(_) => Err(FilesRuntimeError::Store(
                        facets_store::StoreError::InvalidFileMaterializationState {
                            cause: facets_store::StoreFileMaterializationCause::Direct,
                        },
                    )),
                    None => self.upsert_file_manifest_tombstone(NewFileManifestTombstone {
                        tombstone_id: format!("tombstone-{}", super::unique_session_suffix()),
                        target: facets_store::FileManifestTombstoneTarget::Revision(
                            facets_store::FileRevisionTombstoneTarget {
                                file_id: manifest.file_id.clone(),
                                revision_id: manifest.revision_id.clone(),
                                scope_id: manifest.scope_id.clone(),
                                encrypted_size_bytes,
                                plaintext_size_bytes: manifest.plaintext_size_bytes,
                                manifest_generation: manifest.manifest_generation,
                                revision_object_id: match &manifest.revision_object_id {
                                    Some(bound) => Some(bound.clone()),
                                    None => self.relay_object_begun_for_revision(
                                        &manifest.file_id,
                                        &manifest.revision_id,
                                        facets_store::FileRevisionRendition::Original,
                                    )?,
                                },
                                client_mutation_id: facets_crypto::generate_prefixed_id("delete"),
                                cleanup_objects: match &manifest.preview_relay_object_id {
                                    Some(bound) => Some(bound.clone()),
                                    None => self.relay_object_begun_for_revision(
                                        &manifest.file_id,
                                        &manifest.revision_id,
                                        facets_store::FileRevisionRendition::Preview,
                                    )?,
                                }
                                .zip(manifest.preview.as_ref())
                                .map(|(object_id, preview)| {
                                    facets_store::FileTombstoneCleanupObject {
                                        rendition: facets_store::FileRevisionRendition::Preview,
                                        object_id,
                                        relay_file_id: preview.relay_file_id.clone(),
                                        relay_revision_id: preview.relay_revision_id.clone(),
                                        client_mutation_id: facets_crypto::generate_prefixed_id(
                                            "delete",
                                        ),
                                    }
                                })
                                .into_iter()
                                .collect(),
                            },
                        ),
                        reason: facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON.to_string(),
                        retry_count: 0,
                        next_retry_after_unix_ms: None,
                        last_failure: None,
                        state: FileManifestTombstoneState::DeletePending,
                    }),
                }
            },
        )?
    }

    fn relay_object_begun_for_revision(
        &self,
        file_id: &str,
        revision_id: &str,
        rendition: facets_store::FileRevisionRendition,
    ) -> Result<Option<String>, FilesRuntimeError> {
        Ok(self
            .list_file_upload_jobs()?
            .into_iter()
            .filter(|job| {
                job.file_id == file_id
                    && job.revision_id == revision_id
                    && job.rendition == rendition
            })
            .find_map(|job| job.relay_object_id))
    }

    pub(super) fn permanent_delete_publication(
        &self,
        tombstone: &StoredFileManifestTombstone,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PermanentDeletePublication, FilesRuntimeError> {
        let revision = tombstone.target.revision()?;
        if revision.revision_object_id.is_none() {
            return Ok(PermanentDeletePublication::Published);
        }
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        let mut store = self.store.files_store_handle_lock()?;
        let authority = store
            .load_sync_authority_state(&revision.scope_id, &stream_id)?
            .ok_or(facets_store::StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        let mut authored = None;
        for operation in store.list_file_tree_operations(space_id, &stream_id)? {
            if !operation_has_matching_permanent_delete(
                &operation,
                &revision.file_id,
                &revision.revision_id,
            )? {
                continue;
            }
            if operation.admission_status != FileTreeAdmissionStatus::Local {
                if permanent_delete_authorized_at_epoch(
                    &authority,
                    &operation,
                    operation.authority_generation,
                ) {
                    return Ok(PermanentDeletePublication::Published);
                }
                continue;
            }
            authored = Some(operation);
        }
        let Some(operation) = authored else {
            return Ok(PermanentDeletePublication::Unauthored);
        };
        let Some(local_update_sequence) = operation.envelope_sequence else {
            return Ok(PermanentDeletePublication::Awaiting);
        };
        Ok(
            match store.load_native_local_update_publication(
                &revision.scope_id,
                &stream_id,
                local_update_sequence,
            )? {
                None | Some(SyncOutboxLocalUpdatePublication::Awaiting) => {
                    PermanentDeletePublication::Awaiting
                }
                Some(SyncOutboxLocalUpdatePublication::Published) => {
                    PermanentDeletePublication::Published
                }
                Some(SyncOutboxLocalUpdatePublication::RefusedByCurrentAuthority) => {
                    PermanentDeletePublication::Refused
                }
            },
        )
    }

    pub(super) fn discard_unpublished_permanent_file_delete(
        &self,
        tombstone: &StoredFileManifestTombstone,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, FilesRuntimeError> {
        let revision = tombstone.target.revision()?;
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        let mut store = self.store.files_store_handle_lock()?;
        let mut operation_id = None;
        for operation in store.list_file_tree_operations(space_id, &stream_id)? {
            if operation.admission_status == FileTreeAdmissionStatus::Local
                && operation_has_matching_permanent_delete(
                    &operation,
                    &revision.file_id,
                    &revision.revision_id,
                )?
            {
                operation_id = Some(operation.operation_id);
            }
        }
        Ok(store.discard_unpublished_permanent_file_delete(
            UnpublishedPermanentFileDeleteDiscard {
                scope_id: revision.scope_id.clone(),
                space_id: space_id.clone(),
                stream_id,
                operation_id,
                tombstone_id: tombstone.tombstone_id.clone(),
            },
        )?)
    }
}
