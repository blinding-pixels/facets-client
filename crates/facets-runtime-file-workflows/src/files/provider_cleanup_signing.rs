use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::FilesRuntimeError;
use facets_crypto::{
    sign_b2_cleanup_envelope, B2CleanupEnvelope, B2CleanupOperation, B2CleanupSigner,
};
use facets_store::{
    ProviderCleanupOutcome, SignedProviderCleanupRequest, SpaceAuthorityState, SpaceCleanupState,
    StoreError,
};

pub(crate) enum CleanupNamespace<'a> {
    Space(&'a str),
    Backups,
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub(crate) fn cleanup_account_id(&self) -> Result<String, FilesRuntimeError> {
        self.authority
            .lock_account_binding()
            .map_err(|error| { drop(error); super::delegation::report_files_failure(self,crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_ACCOUNT_BINDING_POISONED.into()); StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None } })?
            .as_ref()
            .map(|binding| binding.account_id.clone())
            .ok_or(FilesRuntimeError::ProviderCleanup {
                outcome: ProviderCleanupOutcome::AuthorityDenied,
                retry_after_ms: None,
            diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_CLEANUP_ACCOUNT_ID_1_AUTHORITY_DENIED,
})
    }

    pub(crate) fn owns_cleanup_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, FilesRuntimeError> {
        let account = self.cleanup_account_id()?;
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_host_space_structure_record(space_id)?
            .is_some_and(|space| space.owner_account_subject == account))
    }

    pub(crate) fn sign_provider_cleanup(
        &self,
        namespace: CleanupNamespace<'_>,
        mutation_id: String,
        coordinates: Option<(String, String)>,
    ) -> Result<SignedProviderCleanupRequest, FilesRuntimeError> {
        let signed = self
            .host
            .with_host_local_root(|root| {
                let signer = match namespace {
                    CleanupNamespace::Space(space_id) => B2CleanupSigner::SpaceFounder { space_id },
                    CleanupNamespace::Backups => B2CleanupSigner::Account,
                };
                let (operation, file_name, file_id) = match coordinates {
                    Some((name, id)) => {
                        (B2CleanupOperation::ExactVersionDelete, Some(name), Some(id))
                    }
                    None => (B2CleanupOperation::NamespaceDelete, None, None),
                };
                sign_b2_cleanup_envelope(
                    root,
                    signer,
                    B2CleanupEnvelope {
                        version: 1,
                        operation,
                        signer_public_key: signer.public_key(root),
                        namespace_path: signer.namespace(root),
                        file_name,
                        file_id,
                        client_mutation_id: mutation_id,
                    },
                )
            })
            .map_err(|error| { self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_SIGN_ROOT_UNAVAILABLE,error.reason.diagnostic_class()); FilesRuntimeError::LocalStoreNotOpen {
                state: self.authority.state(),
            } })?
            .map_err(|error| {
                self.files.store.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_SIGN_PROVIDER_CLEANUP_1_AUTHORITY_DENIED,
                    facets_runtime_foundation::runtime_b2_cleanup_envelope_error_class(&error),
                );
                FilesRuntimeError::ProviderCleanup {
                    outcome: ProviderCleanupOutcome::AuthorityDenied,
                    retry_after_ms: None,
                    diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_SIGN_PROVIDER_CLEANUP_1_AUTHORITY_DENIED,
                }
            })?;
        SignedProviderCleanupRequest::new(serde_json::to_vec(&signed).map_err(|error| {
            self.files.store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_ENVELOPE_SERIALIZE,
                crate::JsonFailureSite::FilesCleanupSigningEnvelopeJson.class(error.classify()),
            );
            StoreError::InvalidFileMaterializationState {
                cause: facets_store::StoreFileMaterializationCause::Direct,
            }
        })?)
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
        })
        .map_err(FilesRuntimeError::from)
    }

    pub(super) fn expected_revision_object_key(
        &self,
        space_id: &facets_sync::SpaceId,
        object_id: &str,
    ) -> Result<String, FilesRuntimeError> {
        self.host
            .with_host_local_root(|root| {
                facets_crypto::b2_revision_object_key(
                    &B2CleanupSigner::SpaceFounder {
                        space_id: space_id.as_str(),
                    }
                    .namespace(root),
                    object_id,
                )
            })
            .map_err(|error| { self.files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_OBJECT_KEY_ROOT_UNAVAILABLE,error.reason.diagnostic_class()); FilesRuntimeError::LocalStoreNotOpen {
                state: self.authority.state(),
            } })?
            .map_err(|error| {
                self.files.store.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_EXPECTED_REVISION_OBJECT_KEY_1_PROVIDER_CONFIGURATION,
                    facets_runtime_foundation::runtime_b2_space_namespace_error_class(&error),
                );
                FilesRuntimeError::ProviderCleanup {
                    outcome: ProviderCleanupOutcome::ProviderConfiguration,
                    retry_after_ms: None,
                    diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_EXPECTED_REVISION_OBJECT_KEY_1_PROVIDER_CONFIGURATION,
                }
            })
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_prepare_space_cleanup_request(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceCleanupState, FilesRuntimeError> {
        self.prepare_space_cleanup_request(space_id)
    }

    pub(crate) fn prepare_space_cleanup_request(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceCleanupState, FilesRuntimeError> {
        let _store_access = self.authority.enter_store_access().ok_or_else(|| {
            self.files.store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_TRANSITION_REFUSED,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
            );
            FilesRuntimeError::Store(StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            })
        })?;
        self.host.ensure_local_store_open()?;
        if !self.owns_cleanup_space(space_id)? {
            return Err(FilesRuntimeError::ProviderCleanup {
                outcome: ProviderCleanupOutcome::AuthorityDenied,
                retry_after_ms: None,
            diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_PREPARE_SPACE_CLEANUP_REQUEST_1_AUTHORITY_DENIED,
});
        }
        {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if store
                .load_space_authority_record(space_id)?
                .is_none_or(|space| space.authority_state != SpaceAuthorityState::Closed)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                }
                .into());
            }
            if let Some(request) =
                store
                    .load_space_cleanup_request(space_id)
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
            {
                return Ok(request.state);
            }
        }
        let request = self.sign_provider_cleanup(
            CleanupNamespace::Space(space_id),
            format!("space-cleanup-{space_id}"),
            None,
        )?;
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .prepare_space_cleanup_request(space_id, request)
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
            .state)
    }

    pub fn space_cleanup_status(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<&'static str>, StoreError> {
        let locally_owned = self.owns_cleanup_space(space_id).map_err(|error| {
            self.files.store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_SPACE_OWNERSHIP_FAILED,
                error.diagnostic_class(),
            );
            StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }
        })?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .space_cleanup_status(space_id, locally_owned)
    }
}
