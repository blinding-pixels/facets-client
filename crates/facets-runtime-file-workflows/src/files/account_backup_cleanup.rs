use super::object_broker_transport::ObjectBrokerClient;
use super::revision_delete::settle_provider_cleanup;
use crate::files::provider_cleanup_signing::CleanupNamespace;
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::{FilesRuntimeError, RuntimeCloudSessionFenceVerifier};
use facets_store::{AccountDeletionState, SignedProviderCleanupRequest};

impl<H: FilesRuntimeHost + ?Sized> RuntimeFiles<'_, H> {
    pub fn sign_account_backup_cleanup(
        &self,
        client_mutation_id: &str,
    ) -> Result<SignedProviderCleanupRequest, FilesRuntimeError> {
        self.sign_provider_cleanup(
            CleanupNamespace::Backups,
            format!("account-deletion-{client_mutation_id}"),
            None,
        )
    }

    pub fn sign_owned_space_cleanup(
        &self,
        space_id: &str,
    ) -> Result<SignedProviderCleanupRequest, FilesRuntimeError> {
        self.sign_provider_cleanup(
            CleanupNamespace::Space(space_id),
            format!("space-cleanup-{space_id}"),
            None,
        )
    }

    fn drain_owned_space_cleanups(
        &self,
        client: &ObjectBrokerClient,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, FilesRuntimeError> {
        let closures = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)?
            .list_due_owned_space_cleanups(account_id, now_unix_ms)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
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
        let mut changed = false;
        for closure in &closures {
            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            let response =
                client.cleanup(&client.cleanup_endpoint(), &closure.signed_cleanup_request);
            if response.outcome != facets_store::ProviderCleanupOutcome::Complete {
                self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_OWNED_SPACE_CLEANUPS,response.diagnostic);
            }
            if let Some(diagnostic) = response.retry_after_diagnostic {
                self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_OWNED_SPACE_CLEANUPS,diagnostic);
            }

            self.files
                .ensure_file_cloud_session_fence_current(verifier)?;
            let settlement = settle_provider_cleanup(
                response.outcome,
                response.retry_after_ms,
                facets_sync::AttemptReport::RelayRefused,
                closure.attempt_count,
                now_unix_ms,
            );
            let complete = settlement.is_none();
            let retry = settlement.and_then(|settlement| settlement.next_attempt_unix_ms);
            self.store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(crate::RuntimeStoreAccessError::from)?
                .settle_owned_space_cleanup(closure, complete, response.outcome.as_str(), retry)?;
            changed = true;
        }
        Ok(changed)
    }

    pub(crate) fn drain_account_backup_cleanup(
        &self,
        client: &ObjectBrokerClient,
        verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        now_unix_ms: u64,
    ) -> Result<bool, FilesRuntimeError> {
        let account_id = self.cleanup_account_id()?;
        let Some(request) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)?
            .load_account_deletion_request(&account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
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
            })?
        else {
            return Ok(false);
        };
        if request.state != AccountDeletionState::DeletionStarted && !request.backup_cleanup_owed {
            return Ok(false);
        }
        self.host.ensure_local_store_open()?;
        let owned_changed =
            self.drain_owned_space_cleanups(client, verifier, &account_id, now_unix_ms)?;
        let backup_cleanup_due = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                error
            })
            .map_err(crate::RuntimeStoreAccessError::from)?
            .account_backup_cleanup_due(&account_id, now_unix_ms)?;
        if !backup_cleanup_due {
            return Ok(owned_changed);
        }
        self.files
            .ensure_file_cloud_session_fence_current(verifier)?;
        let response = client.cleanup(
            &client.cleanup_endpoint(),
            &request.signed_backup_cleanup_request,
        );
        if response.outcome != facets_store::ProviderCleanupOutcome::Complete {
            self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_ACCOUNT_BACKUP_CLEANUP,response.diagnostic);
        }
        if let Some(diagnostic) = response.retry_after_diagnostic {
            self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_ACCOUNT_BACKUP_CLEANUP,diagnostic);
        }

        self.files
            .ensure_file_cloud_session_fence_current(verifier)?;
        let settlement = settle_provider_cleanup(
            response.outcome,
            response.retry_after_ms,
            facets_sync::AttemptReport::RelayRefused,
            request.attempt_count,
            now_unix_ms,
        );
        let complete = settlement.is_none();
        let retry = settlement.and_then(|settlement| settlement.next_attempt_unix_ms);
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)?;
        if request.backup_cleanup_owed {
            store
                .settle_owed_account_backup_cleanup(
                    &request,
                    complete,
                    response.outcome.as_str(),
                    retry,
                    now_unix_ms,
                )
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
        } else {
            store
                .settle_account_deletion_step(
                    &request,
                    if complete {
                        AccountDeletionState::BackupsDeleted
                    } else {
                        request.state
                    },
                    response.outcome.as_str(),
                    retry,
                )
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
        }
        Ok(true)
    }
}
