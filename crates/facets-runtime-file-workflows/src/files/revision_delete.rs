use super::{
    object_broker_transport::{DeleteFileRevisionRequest, ObjectBrokerClient},
    tree_manifest_projection::ReceivedPermanentFileDeleteProjection,
    FilesRuntime,
};
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::{FilesRuntimeError, RuntimeCloudSessionFenceVerifier};
use facets_store::{
    FileManifestTombstoneState, FileRevisionRendition, NewFileManifestTombstone,
    StoredFileManifestTombstone,
};
use facets_sync::relay::transport::object_broker::DeleteFileRevisionResponse;

const MAX_CLEANUP_RETRY_ATTEMPTS: u32 = 8;

pub(super) struct PreparedFileRevisionDelete {
    pub(super) tombstone: StoredFileManifestTombstone,
    pub(super) cloud_complete: bool,
}

impl FilesRuntime {
    pub(super) fn pending_file_revision_deletes(
        &self,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredFileManifestTombstone>, FilesRuntimeError> {
        let due = self
            .store
            .files_store_handle_lock()?
            .list_due_file_manifest_tombstone_ids(now_unix_ms)?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let authorities = self
            .store
            .files_store_handle_lock()?
            .list_space_authority_records()?;
        let mut pending = Vec::new();
        for tombstone in self.list_file_manifest_tombstones()? {
            if !due.contains(&tombstone.tombstone_id) {
                continue;
            }
            if let facets_store::FileManifestTombstoneTarget::Revision(revision) = &tombstone.target
            {
                if authorities.iter().any(|authority| {
                    authority.sync_scope_id == revision.scope_id
                        && authority.authority_state == facets_store::SpaceAuthorityState::Closed
                }) {
                    self.mark_file_revision_tombstone_state(
                        &tombstone,
                        FileManifestTombstoneState::DeleteCompleted,
                    )?;
                    continue;
                }
            }
            pending.push(tombstone);
        }
        Ok(pending)
    }

    pub(super) fn defer_file_revision_delete(
        &self,
        tombstone: &StoredFileManifestTombstone,
        now_unix_ms: u64,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        let next_retry_after_unix_ms = facets_sync::settle_attempt(
            facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation),
            u64::from(tombstone.retry_count),
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms);
        self.upsert_file_manifest_tombstone(NewFileManifestTombstone {
            tombstone_id: tombstone.tombstone_id.clone(),
            target: tombstone.target.clone(),
            reason: tombstone.reason.clone(),
            retry_count: tombstone.retry_count.saturating_add(1),
            next_retry_after_unix_ms,
            last_failure: next_retry_after_unix_ms.map(|_| {
                tombstone
                    .last_failure
                    .clone()
                    .unwrap_or_else(|| "delete-deferred".to_string())
            }),
            state: tombstone.state,
        })
    }

    fn delete_original_revision(
        &self,
        client: &ObjectBrokerClient,
        revision: &facets_store::FileRevisionTombstoneTarget,
    ) -> Result<DeleteFileRevisionResponse, FilesRuntimeError> {
        let original_upload = self.list_file_upload_jobs()?.into_iter().find(|job| {
            job.file_id == revision.file_id
                && job.revision_id == revision.revision_id
                && job.rendition == FileRevisionRendition::Original
        });
        let landed = match original_upload {
            Some(job) => super::delegation::upload_session_landed(client, &job)?,
            None => revision.revision_object_id.is_some(),
        };
        if !landed {
            return Ok(DeleteFileRevisionResponse {
                provider_object_key: String::new(),
                provider_file_id: String::new(),
                deleted: true,
            });
        }
        client.delete_file_revision(revision_delete_request(
            revision,
            FileRevisionRendition::Original,
        )?)
    }

    pub(super) fn prepare_file_revision_delete_with_broker(
        &self,
        client: &ObjectBrokerClient,
        mut tombstone: StoredFileManifestTombstone,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<PreparedFileRevisionDelete, FilesRuntimeError> {
        if !matches!(
            tombstone.state,
            FileManifestTombstoneState::DeletePending | FileManifestTombstoneState::GcReady
        ) {
            return Err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_REVISION_DELETE_PREPARE_FILE_REVISION_DELETE_WITH_BROKER_CONTRACT_1));
        }
        let mut cloud_complete = tombstone.state == FileManifestTombstoneState::DeleteCompleted;
        if tombstone.state == FileManifestTombstoneState::DeletePending {
            let response = self.delete_original_revision(client, tombstone.target.revision()?)?;
            cloud_complete = response.deleted
                && tombstone
                    .cleanup_objects
                    .iter()
                    .all(|object| object.cleanup_completed);
            self.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
            tombstone = self.mark_file_revision_tombstone_state(
                &tombstone,
                FileManifestTombstoneState::GcReady,
            )?;
        }
        Ok(PreparedFileRevisionDelete {
            tombstone,
            cloud_complete,
        })
    }

    pub(super) fn complete_file_revision_delete(
        &self,
        prepared: PreparedFileRevisionDelete,
    ) -> Result<(), FilesRuntimeError> {
        if prepared.tombstone.reason == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON {
            self.complete_file_local_cleanup(
                &prepared.tombstone.target.revision()?.file_id,
                &prepared.tombstone.target.revision()?.scope_id,
            )?;
        }
        if prepared.cloud_complete {
            self.mark_file_revision_tombstone_state(
                &prepared.tombstone,
                FileManifestTombstoneState::DeleteCompleted,
            )?;
        }
        Ok(())
    }

    pub(super) fn mark_file_revision_tombstone_state(
        &self,
        tombstone: &StoredFileManifestTombstone,
        state: FileManifestTombstoneState,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        self.upsert_file_manifest_tombstone(NewFileManifestTombstone {
            tombstone_id: tombstone.tombstone_id.clone(),
            target: tombstone.target.clone(),
            reason: tombstone.reason.clone(),
            retry_count: tombstone.retry_count,
            next_retry_after_unix_ms: None,
            last_failure: None,
            state,
        })
    }

    pub(super) fn record_file_revision_delete_failure(
        &self,
        tombstone: &StoredFileManifestTombstone,
        error: &FilesRuntimeError,
        now_unix_ms: u64,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        let retry_count = tombstone.retry_count.saturating_add(1);
        let next_retry_after_unix_ms =
            settle_revision_delete_attempt(error, tombstone.retry_count, now_unix_ms);
        self.upsert_file_manifest_tombstone(NewFileManifestTombstone {
            tombstone_id: tombstone.tombstone_id.clone(),
            target: tombstone.target.clone(),
            reason: tombstone.reason.clone(),
            retry_count,
            next_retry_after_unix_ms,
            last_failure: Some(error.persisted_reason()),
            state: if next_retry_after_unix_ms.is_some() {
                tombstone.state
            } else {
                FileManifestTombstoneState::DeleteFailed
            },
        })
    }

    pub(super) fn apply_received_permanent_file_delete(
        &self,
        space_id: &facets_sync::SpaceId,
        deletion: ReceivedPermanentFileDeleteProjection,
    ) -> Result<(), FilesRuntimeError> {
        let manifest = self.load_file_manifest_row(&deletion.file_id)?;
        if manifest.as_ref().is_some_and(|manifest| {
            manifest.space_id != *space_id
                || manifest.revision_id != deletion.revision_id
                || manifest
                    .revision_object_id
                    .as_ref()
                    .is_some_and(|bound| deletion.revision_object_id.as_ref() != Some(bound))
        }) {
            return Err(facets_store::StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
            .into());
        }
        let existing_tombstone = self.load_file_manifest_tombstone(&deletion.file_id)?;
        if existing_tombstone.as_ref().is_some_and(|tombstone| {
            tombstone.reason == facets_store::FILE_PERMANENT_DELETE_TOMBSTONE_REASON
                && tombstone.state == FileManifestTombstoneState::DeletePending
        }) {
            if manifest.is_some() {
                self.store
                    .files_store_handle_lock()?
                    .hide_file_manifest_for_pending_permanent_delete(&deletion.file_id)?;
            }
            return Ok(());
        }
        if existing_tombstone.is_none() {
            let scope_id = self
                .store
                .files_store_handle_lock()?
                .load_space_authority_record(space_id)?
                .ok_or(facets_store::StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                })?
                .sync_scope_id;
            let tombstone = NewFileManifestTombstone {
                tombstone_id: format!("received-delete-{}", deletion.file_id),
                target: facets_store::FileManifestTombstoneTarget::Revision(
                    facets_store::FileRevisionTombstoneTarget {
                        file_id: deletion.file_id.clone(),
                        revision_id: deletion.revision_id.clone(),
                        scope_id,
                        encrypted_size_bytes: facets_crypto::encrypted_file_revision_size(
                            deletion.plaintext_size_bytes,
                        )
                        .ok_or(
                            facets_store::StoreError::InvalidFileMaterializationState {
                                cause: facets_store::StoreFileMaterializationCause::Direct,
                            },
                        )?,
                        plaintext_size_bytes: deletion.plaintext_size_bytes,
                        manifest_generation: deletion.manifest_generation,
                        revision_object_id: deletion.revision_object_id.clone(),
                        client_mutation_id: facets_crypto::generate_prefixed_id("delete"),
                        cleanup_objects: deletion
                            .preview_object_id
                            .clone()
                            .zip(deletion.preview_relay_address.clone())
                            .map(|(object_id, (relay_file_id, relay_revision_id))| {
                                facets_store::FileTombstoneCleanupObject {
                                    rendition: FileRevisionRendition::Preview,
                                    object_id,
                                    relay_file_id,
                                    relay_revision_id,
                                    client_mutation_id: facets_crypto::generate_prefixed_id(
                                        "delete",
                                    ),
                                }
                            })
                            .into_iter()
                            .collect(),
                    },
                ),
                reason: "received-permanent-delete".into(),
                retry_count: 0,
                next_retry_after_unix_ms: None,
                last_failure: None,
                state: FileManifestTombstoneState::GcReady,
            };
            self.store
                .files_store_handle_lock()?
                .record_received_file_delete(
                    tombstone,
                    &deletion.file_id,
                    space_id,
                    deletion.deleted_by_device_id.as_deref(),
                )?;
        }
        let Some(manifest) = self.load_file_manifest_row(&deletion.file_id)? else {
            return self.remove_file_manifest_state_for_tombstone(&deletion.file_id);
        };
        if manifest.space_id != *space_id || manifest.revision_id != deletion.revision_id {
            return Err(FilesRuntimeError::Store(
                facets_store::StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ));
        }
        self.complete_file_local_cleanup(&manifest.file_id, &manifest.scope_id)
    }

    fn complete_file_local_cleanup(
        &self,
        file_id: &str,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<(), FilesRuntimeError> {
        self.delete_file_access_sessions_for_file(file_id)?;
        if let Some(metadata) = self.load_file_metadata(file_id)? {
            if let Some(relative_path) = metadata.materialized_relative_path.as_deref() {
                let absolute_path = self.resolve_relative_path(relative_path)?;
                if absolute_path.exists() {
                    std::fs::remove_file(&absolute_path).map_err(|error| {
                        FilesRuntimeError::io(
                            "delete-materialized-file",
                            error.kind(),crate::IoFailureSite::FilesIoRevisionDeleteCompleteFileLocalCleanupFailure1)
                    })?;
                }
            }
        }
        self.delete_file_metadata(file_id)?;
        if let Some(journal) = self
            .store
            .files_store_handle_lock()?
            .load_file_materialization_journal(file_id)?
        {
            self.remove_journal_residue(&journal,(crate::IoFailureSite::FilesIoRevisionDeleteCompleteFileLocalCleanupJournalStaged1,crate::IoFailureSite::FilesIoRevisionDeleteCompleteFileLocalCleanupJournalMaterialized1))?;
        }
        self.delete_file_journal(file_id)?;
        self.store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .delete_file_search_rows_for_file_scope(file_id, scope_id)?;
        self.remove_file_manifest_state_for_tombstone(file_id)?;
        Ok(())
    }
}

fn revision_delete_attempt_report(
    error: &FilesRuntimeError,
) -> (facets_sync::AttemptReport, Option<u64>) {
    use facets_store::ProviderCleanupOutcome as Outcome;
    use facets_sync::{AttemptReport, ProcessWait, RefusalReason, RetryReason, Wait};
    match error {
        FilesRuntimeError::ProviderCleanup {
            outcome,
            retry_after_ms,
            ..
        } => match (outcome.disposition(), outcome) {
            (facets_store::ProviderCleanupDisposition::Retry, _) => {
                (AttemptReport::RelayRefused, *retry_after_ms)
            }
            (_, Outcome::AuthorityDenied) => (
                AttemptReport::NotAllowed(RefusalReason::PublishDenied),
                None,
            ),
            _ => (AttemptReport::NotAllowed(RefusalReason::InvalidBody), None),
        },
        FilesRuntimeError::RemoteObjectStoreUnavailable(_)
        | FilesRuntimeError::RemoteMaterializationUnavailable { .. }
        | FilesRuntimeError::ObjectEdge { .. }
        | FilesRuntimeError::ObjectBroker { .. }
        | FilesRuntimeError::Io { .. } => (AttemptReport::RelayUnreachable, None),
        FilesRuntimeError::QuotaDenied | FilesRuntimeError::StaleQuotaReservation => {
            (AttemptReport::RelayRefused, None)
        }
        FilesRuntimeError::RelayDenied(_) => (AttemptReport::RelayRefused, None),
        FilesRuntimeError::Authority(crate::FilesAuthorityError::PublishDenied) => (
            AttemptReport::NotAllowed(RefusalReason::PublishDenied),
            None,
        ),
        FilesRuntimeError::Authority(_) => (
            AttemptReport::Waiting(Wait::Process(ProcessWait::OwnAuthorityCatchUp)),
            None,
        ),
        FilesRuntimeError::Store(_) | FilesRuntimeError::LocalStoreNotOpen { .. } => (
            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
            None,
        ),
        FilesRuntimeError::FileTooLarge { .. }
        | FilesRuntimeError::MaterializationInProgress
        | FilesRuntimeError::MissingFileMetadata(_)
        | FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(_)
        | FilesRuntimeError::MissingRelayConfig
        | FilesRuntimeError::PathEscape => (
            AttemptReport::NotPrepared(RetryReason::LocalPreparation),
            None,
        ),
        FilesRuntimeError::ShareLink(_) => {
            (AttemptReport::NotAllowed(RefusalReason::InvalidBody), None)
        }
    }
}

pub(super) fn settle_revision_delete_attempt(
    error: &FilesRuntimeError,
    retry_count: u32,
    now_unix_ms: u64,
) -> Option<u64> {
    let (report, relay_retry_after_ms) = revision_delete_attempt_report(error);
    match facets_sync::settle_attempt_after_relay_delay(
        report,
        u64::from(retry_count),
        now_unix_ms,
        relay_retry_after_ms,
    )? {
        facets_sync::RowSettlement {
            verdict: facets_sync::RowVerdict::Refuse(_),
            ..
        } => None,
        settlement => settlement.next_attempt_unix_ms,
    }
}

pub(crate) fn is_retryable_revision_delete_error(error: &FilesRuntimeError) -> bool {
    settle_revision_delete_attempt(error, 0, 0).is_some()
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub(super) fn finish_prepared_file_revision_delete(
        &self,
        prepared: &mut PreparedFileRevisionDelete,
        client: &ObjectBrokerClient,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        let space_id = self
            .files
            .file_tree_space_id_for_scope(&prepared.tombstone.target.revision()?.scope_id)?;
        if prepared.cloud_complete
            || !self.owns_cleanup_space(&facets_sync::SpaceId::from(space_id.as_str()))?
        {
            return Ok(());
        }
        self.dispatch_provider_cleanup_tombstone(client, prepared.tombstone.clone(), verifier)?;
        prepared.cloud_complete = true;
        Ok(())
    }

    pub(super) fn dispatch_provider_cleanup_tombstone(
        &self,
        client: &ObjectBrokerClient,
        mut tombstone: StoredFileManifestTombstone,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        use super::provider_cleanup_signing::CleanupNamespace;
        use facets_store::{
            FileManifestTombstoneTarget as Target, ProviderCleanupOutcome as Outcome,
        };
        let account_id = self.cleanup_account_id()?;
        let space_id = match &tombstone.target {
            Target::Revision(revision) => {
                let space = self
                    .files
                    .file_tree_space_id_for_scope(&revision.scope_id)?;
                if !self.owns_cleanup_space(&facets_sync::SpaceId::from(space.as_str()))? {
                    return Err(FilesRuntimeError::ProviderCleanup {
                        outcome: Outcome::AuthorityDenied,
                        retry_after_ms: None,
                    diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_1_AUTHORITY_DENIED,
});
                }
                Some(space)
            }
            Target::Backup {
                account_id: owner, ..
            } if owner == &account_id => None,
            Target::Backup { .. } => {
                return Err(FilesRuntimeError::ProviderCleanup {
                    outcome: Outcome::AuthorityDenied,
                    retry_after_ms: None,
                diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_2_AUTHORITY_DENIED,
})
            }
        };
        if tombstone.signed_cleanup_request.is_none() {
            let (namespace, client_mutation_id, coordinates) = match &tombstone.target {
                Target::Revision(revision) => {
                    let response = self.files.delete_original_revision(client, revision)?;
                    self.files
                        .ensure_file_cloud_session_fence_current(verifier)?;
                    if response.deleted {
                        let space_id = space_id.as_deref().ok_or(
                            facets_store::StoreError::InvalidSpaceAuthorityState {
                                cause: facets_store::StoreSpaceAuthorityCause::Direct,
                            },
                        )?;
                        let endpoint = client.cleanup_endpoint();
                        return self.purge_tombstone_cleanup_objects(
                            client, &endpoint, tombstone, space_id, verifier,
                        );
                    }
                    let object_id = revision.revision_object_id.as_deref().ok_or(
                        FilesRuntimeError::ProviderCleanup {
                            outcome: Outcome::ProviderConfiguration,
                            retry_after_ms: None,
                        diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_3_PROVIDER_CONFIGURATION,
},
                    )?;
                    let expected_key = self.expected_revision_object_key(
                        &facets_sync::SpaceId::from(space_id.as_deref().ok_or(
                            facets_store::StoreError::InvalidSpaceAuthorityState {
                                cause: facets_store::StoreSpaceAuthorityCause::Direct,
                            },
                        )?),
                        object_id,
                    )?;
                    if response.provider_object_key != expected_key {
                        return Err(FilesRuntimeError::ProviderCleanup {
                            outcome: Outcome::ProviderConfiguration,
                            retry_after_ms: None,
                        diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_4_PROVIDER_CONFIGURATION,
});
                    }
                    (
                        CleanupNamespace::Space(space_id.as_deref().ok_or(
                            facets_store::StoreError::InvalidSpaceAuthorityState {
                                cause: facets_store::StoreSpaceAuthorityCause::Direct,
                            },
                        )?),
                        revision.client_mutation_id.clone(),
                        (response.provider_object_key, response.provider_file_id),
                    )
                }
                Target::Backup {
                    provider_object_key,
                    provider_file_id,
                    ..
                } => (
                    CleanupNamespace::Backups,
                    format!("delete-{}", tombstone.tombstone_id),
                    (provider_object_key.clone(), provider_file_id.clone()),
                ),
            };
            let request =
                self.sign_provider_cleanup(namespace, client_mutation_id, Some(coordinates))?;
            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            tombstone = self
                .files
                .store
                .files_store_handle_lock()?
                .save_tombstone_cleanup_request(&tombstone.tombstone_id, request)?;
        }
        let request = tombstone.signed_cleanup_request.clone().ok_or(
            facets_store::StoreError::InvalidFileMaterializationState {
                cause: facets_store::StoreFileMaterializationCause::Direct,
            },
        )?;
        let endpoint = client.cleanup_endpoint();
        tombstone =
            self.send_signed_provider_cleanup(client, &endpoint, &request, tombstone, verifier)?;
        match &tombstone.target {
            Target::Revision(revision) => {
                client.complete_file_revision_delete(&revision_delete_request(
                    revision,
                    FileRevisionRendition::Original,
                )?)?;
                self.files
                    .ensure_file_cloud_session_fence_current(verifier)?;
                let space_id = space_id.as_deref().ok_or(
                    facets_store::StoreError::InvalidSpaceAuthorityState {
                        cause: facets_store::StoreSpaceAuthorityCause::Direct,
                    },
                )?;
                self.purge_tombstone_cleanup_objects(
                    client, &endpoint, tombstone, space_id, verifier,
                )?;
            }
            Target::Backup { account_id, .. } => {
                client.complete_backup_delete(account_id, &tombstone.tombstone_id)?
            }
        }
        self.files.ensure_file_cloud_session_fence_current(verifier)
    }

    fn purge_tombstone_cleanup_objects(
        &self,
        client: &ObjectBrokerClient,
        endpoint: &str,
        mut tombstone: StoredFileManifestTombstone,
        space_id: &str,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        use facets_store::ProviderCleanupOutcome as Outcome;
        let revision = tombstone.target.revision()?.clone();
        for object in &revision.cleanup_objects {
            let rendition = object.rendition;
            let state = tombstone
                .cleanup_objects
                .iter()
                .find(|stored| stored.object.rendition == rendition)
                .ok_or(facets_store::StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                })?;
            if state.cleanup_completed {
                continue;
            }
            let delete_request = revision_delete_request(&revision, rendition)?;
            if state.signed_cleanup_request.is_none() {
                let response = client.delete_file_revision(delete_request.clone())?;
                self.files
                    .ensure_file_cloud_session_fence_current(verifier)?;
                if !response.deleted {
                    let expected_key = self.expected_revision_object_key(
                        &facets_sync::SpaceId::from(space_id),
                        &object.object_id,
                    )?;
                    if response.provider_object_key != expected_key {
                        return Err(FilesRuntimeError::ProviderCleanup {
                            outcome: Outcome::ProviderConfiguration,
                            retry_after_ms: None,
                        diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_REVISION_DELETE_PURGE_TOMBSTONE_CLEANUP_OBJECTS_1_PROVIDER_CONFIGURATION,
});
                    }
                    let request = self.sign_provider_cleanup(
                        super::provider_cleanup_signing::CleanupNamespace::Space(space_id),
                        delete_request.client_mutation_id.clone(),
                        Some((response.provider_object_key, response.provider_file_id)),
                    )?;
                    self.files
                        .ensure_file_cloud_session_fence_current(verifier)?;
                    tombstone = self
                        .files
                        .store
                        .files_store_handle_lock()?
                        .save_tombstone_object_cleanup_request(
                            &tombstone.tombstone_id,
                            rendition,
                            request,
                        )?;
                }
            }
            let signed = tombstone
                .cleanup_objects
                .iter()
                .find(|stored| stored.object.rendition == rendition)
                .and_then(|stored| stored.signed_cleanup_request.clone());
            if let Some(request) = signed {
                tombstone = self.send_signed_provider_cleanup(
                    client, endpoint, &request, tombstone, verifier,
                )?;
                client.complete_file_revision_delete(&delete_request)?;
                self.files
                    .ensure_file_cloud_session_fence_current(verifier)?;
            }
            tombstone = self
                .files
                .store
                .files_store_handle_lock()?
                .complete_tombstone_object_cleanup(&tombstone.tombstone_id, rendition)?;
        }
        Ok(())
    }

    fn send_signed_provider_cleanup(
        &self,
        client: &ObjectBrokerClient,
        endpoint: &str,
        request: &facets_store::SignedProviderCleanupRequest,
        tombstone: StoredFileManifestTombstone,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<StoredFileManifestTombstone, FilesRuntimeError> {
        use facets_store::ProviderCleanupOutcome as Outcome;
        self.host.ensure_local_store_open()?;
        self.files
            .ensure_file_cloud_session_fence_current(verifier)?;
        let response = client.cleanup(endpoint, request);
        if response.outcome != facets_store::ProviderCleanupOutcome::Complete {
            self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_SEND_SIGNED_PROVIDER_CLEANUP,response.diagnostic);
        }
        if let Some(diagnostic) = response.retry_after_diagnostic {
            self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_SEND_SIGNED_PROVIDER_CLEANUP,diagnostic);
        }

        self.files
            .ensure_file_cloud_session_fence_current(verifier)?;
        match response.outcome {
            Outcome::Complete => Ok(tombstone),
            outcome => Err(FilesRuntimeError::ProviderCleanup {
                outcome,
                diagnostic: facets_runtime_foundation::ProviderCleanupFailureSite::FilesRevisionDeleteOutcome.class(outcome),
                retry_after_ms: response.retry_after_ms,
            }),
        }
    }

    pub(super) fn discover_owner_cleanup_tombstones(
        &self,
        client: &ObjectBrokerClient,
    ) -> Result<(), FilesRuntimeError> {
        let account_id = self.cleanup_account_id()?;
        let spaces = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_visible_host_space_structure_records()?;
        let mut discovery_error = None;
        for space in spaces
            .into_iter()
            .filter(|space| space.owner_account_subject == account_id)
        {
            let authority = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_space_authority_record(&space.space_id)?;
            let Some(authority) = authority.filter(|authority| {
                authority.authority_state == facets_store::SpaceAuthorityState::Active
            }) else {
                continue;
            };
            self.ensure_current_file_scope_grant(&authority.sync_scope_id)?;
            let entries = match client.pending_revision_deletes(&authority.sync_scope_id) {
                Ok(entries) => entries,
                Err(error) => {
                    discovery_error.get_or_insert(error);
                    continue;
                }
            };
            if entries.is_empty() {
                continue;
            }
            let stream_id = facets_sync::files_tree_stream_id(&space.space_id);
            let operations = self
                .files
                .store
                .files_store_handle_lock()?
                .list_file_tree_operations(&space.space_id, &stream_id)?;
            let mut permanently_deleted = None;
            for entry in entries {
                if self
                    .files
                    .load_file_manifest_tombstone(&entry.file_id)?
                    .is_some()
                {
                    continue;
                }
                let Some(manifest) = self.files.load_file_manifest_row(&entry.file_id)? else {
                    continue;
                };
                if manifest.space_id != space.space_id
                    || manifest.scope_id != authority.sync_scope_id
                    || manifest.revision_id != entry.file_revision_id
                {
                    continue;
                }
                if permanently_deleted.is_none() {
                    permanently_deleted = Some(
                        super::tree_manifest_projection::collect_remote_files_index_projections(
                            self.files,
                            &space.space_id,
                            &authority.sync_scope_id,
                            &stream_id,
                            &operations,
                        )?
                        .permanently_deleted,
                    );
                }
                let Some(deletion) = permanently_deleted
                    .as_ref()
                    .and_then(|deletions| {
                        deletions.iter().find(|deletion| {
                            deletion.file_id == entry.file_id
                                && deletion.revision_id == entry.file_revision_id
                        })
                    })
                    .cloned()
                else {
                    continue;
                };
                self.files
                    .apply_received_permanent_file_delete(&space.space_id, deletion)?;
            }
        }
        discovery_error.map_or(Ok(()), Err)
    }

    pub(super) fn drain_space_cleanup_requests(
        &self,
        client: &ObjectBrokerClient,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        now_unix_ms: u64,
    ) -> Result<bool, FilesRuntimeError> {
        use facets_store::StoreError;
        let mut status_changed = false;
        let spaces = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_space_authority_records()?;
        let mut requests = Vec::new();
        for space in spaces {
            if space.authority_state != facets_store::SpaceAuthorityState::Closed
                || !self.owns_cleanup_space(&space.space_id)?
            {
                continue;
            }
            let request = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_space_cleanup_request(&space.space_id)
                .inspect_err(|error| {
                    if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                        error
                    {
                        if *cause != facets_store::StoreFileMaterializationCause::Direct {
                            self.diagnostics.record_runtime_local_failure(
                                "provider-cleanup",
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                        error,
                                    );
                                    facets_runtime_foundation::runtime_sync_store_error_class(error)
                                },
                                false,
                            );
                        }
                    }
                })?;
            if let Some(request) = request {
                requests.push(request);
                continue;
            }
            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            self.prepare_space_cleanup_request(&space.space_id)?;
            status_changed = true;
            requests.push(
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .load_space_cleanup_request(&space.space_id)
                    .inspect_err(|error| {
                        if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                            error
                        {
                            if *cause != facets_store::StoreFileMaterializationCause::Direct {
                                self.diagnostics.record_runtime_local_failure(
                                    "provider-cleanup",
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    {
                                        self.diagnostics.record_store_error_causes(
                                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                            error,
                                        );
                                        facets_runtime_foundation::runtime_sync_store_error_class(
                                            error,
                                        )
                                    },
                                    false,
                                );
                            }
                        }
                    })?
                    .ok_or(StoreError::InvalidSpaceAuthorityState {
                        cause: facets_store::StoreSpaceAuthorityCause::Direct,
                    })?,
            );
        }
        let due = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_due_space_cleanup_ids(now_unix_ms)?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let mut requests = requests
            .into_iter()
            .filter(|request| due.contains(&request.space_id))
            .collect::<Vec<_>>()
            .into_iter();
        while let Some(mut request) = requests.next() {
            if let Err(error) = self.attempt_space_cleanup_request(
                client,
                verifier,
                &mut request,
                now_unix_ms,
                &mut status_changed,
            ) {
                self.defer_space_cleanup_request(&request, now_unix_ms)?;
                for remaining in requests {
                    self.defer_space_cleanup_request(&remaining, now_unix_ms)?;
                }
                return Err(error);
            }
        }
        Ok(status_changed)
    }

    pub(super) fn defer_due_space_cleanups(
        &self,
        now_unix_ms: u64,
    ) -> Result<(), FilesRuntimeError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let mut requests = Vec::new();
        for space_id in store.list_due_space_cleanup_ids(now_unix_ms)? {
            if let Some(request) = store.load_space_cleanup_request(&space_id)? {
                requests.push(request);
            }
        }
        drop(store);
        for request in requests {
            self.defer_space_cleanup_request(&request, now_unix_ms)?;
        }
        Ok(())
    }

    fn defer_space_cleanup_request(
        &self,
        request: &facets_store::StoredSpaceCleanupRequest,
        now_unix_ms: u64,
    ) -> Result<(), FilesRuntimeError> {
        let retry = facets_sync::settle_attempt(
            facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation),
            u64::from(request.attempt_count),
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms);
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .update_space_cleanup_request(
                request,
                facets_store::SpaceCleanupState::InProgress,
                facets_store::ProviderCleanupOutcome::ProviderUnavailable,
                retry,
            )?;
        Ok(())
    }

    fn attempt_space_cleanup_request(
        &self,
        client: &ObjectBrokerClient,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        request: &mut facets_store::StoredSpaceCleanupRequest,
        now_unix_ms: u64,
        status_changed: &mut bool,
    ) -> Result<(), FilesRuntimeError> {
        use facets_store::{ProviderCleanupOutcome as Outcome, SpaceCleanupState as State};
        let endpoint = client.cleanup_endpoint();
        let mut in_progress_answers = 0;
        loop {
            self.host.ensure_local_store_open()?;
            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            let response = client.cleanup(&endpoint, &request.request);
            if response.outcome != Outcome::Complete {
                self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_SPACE_CLEANUP_REQUESTS,response.diagnostic);
            }
            if let Some(diagnostic) = response.retry_after_diagnostic {
                self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_SPACE_CLEANUP_REQUESTS,diagnostic);
            }
            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            let settlement = settle_provider_cleanup(
                response.outcome,
                response.retry_after_ms,
                facets_sync::AttemptReport::Waiting(facets_sync::Wait::Data(
                    facets_sync::DataWait::PersonMustAct,
                )),
                request.attempt_count,
                now_unix_ms,
            );
            let (state, retry) = match settlement {
                None => (State::Complete, None),
                Some(facets_sync::RowSettlement {
                    verdict:
                        facets_sync::RowVerdict::Wait(facets_sync::Wait::Data(
                            facets_sync::DataWait::PersonMustAct,
                        )),
                    ..
                }) => (State::NeedsAttention, None),
                Some(settlement) => (State::InProgress, settlement.next_attempt_unix_ms),
            };
            let previous_status = request.state.ui_status();
            *request = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .update_space_cleanup_request(request, state, response.outcome, retry)
                .inspect_err(|error| {
                    if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                        error
                    {
                        if *cause != facets_store::StoreFileMaterializationCause::Direct {
                            self.diagnostics.record_runtime_local_failure(
                                "provider-cleanup",
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                        error,
                                    );
                                    facets_runtime_foundation::runtime_sync_store_error_class(error)
                                },
                                false,
                            );
                        }
                    }
                })?;
            *status_changed |= request.state.ui_status() != previous_status;
            if response.outcome == Outcome::InProgress {
                in_progress_answers += 1;
            }
            if response.outcome != Outcome::InProgress
                || in_progress_answers == MAX_CLEANUP_RETRY_ATTEMPTS
                || !request.state.is_pending()
            {
                break;
            }
        }
        Ok(())
    }
}

pub(super) fn settle_provider_cleanup(
    outcome: facets_store::ProviderCleanupOutcome,
    retry_after_ms: Option<u64>,
    refused: facets_sync::AttemptReport,
    attempt_count: u32,
    now_unix_ms: u64,
) -> Option<facets_sync::RowSettlement> {
    use facets_store::ProviderCleanupOutcome as Outcome;
    use facets_sync::AttemptReport;
    let report = match outcome {
        Outcome::Complete => AttemptReport::Delivered,
        Outcome::AuthorityDenied | Outcome::InvalidRequest => refused,
        Outcome::ProviderUnavailable => AttemptReport::RelayUnreachable,
        Outcome::InProgress
        | Outcome::RateLimited
        | Outcome::ProviderConfiguration
        | Outcome::RetentionBlocked => AttemptReport::RelayRefused,
    };
    facets_sync::settle_attempt_after_relay_delay(
        report,
        u64::from(attempt_count),
        now_unix_ms,
        retry_after_ms,
    )
}

fn revision_delete_request(
    revision: &facets_store::FileRevisionTombstoneTarget,
    rendition: FileRevisionRendition,
) -> Result<DeleteFileRevisionRequest, facets_store::StoreError> {
    let (file_id, file_revision_id, client_mutation_id) = match rendition {
        FileRevisionRendition::Original => (
            revision.file_id.clone(),
            revision.revision_id.clone(),
            revision.client_mutation_id.clone(),
        ),
        rendition => revision
            .cleanup_objects
            .iter()
            .find(|object| object.rendition == rendition)
            .map(|object| {
                (
                    object.relay_file_id.clone(),
                    object.relay_revision_id.clone(),
                    object.client_mutation_id.clone(),
                )
            })
            .ok_or(facets_store::StoreError::InvalidFileMaterializationState {
                cause: facets_store::StoreFileMaterializationCause::Direct,
            })?,
    };
    Ok(DeleteFileRevisionRequest {
        client_mutation_id,
        file_id,
        file_revision_id,
        scope_id: revision.scope_id.clone(),
    })
}
