use super::{MlsRuntimeHost, RuntimeMls};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::RuntimeStoreAccessError;
use facets_crypto::{
    account_binding_public_key_bytes, export_openmls_device_signing_key_pair_bytes,
    generate_openmls_device_signing_key_pair, issue_device_identity_certificate,
    issue_mls_leaf_certificate, openmls_device_signing_key_pair_from_bytes,
    DeviceIdentityCertificateIssueRequest, MlsLeafCertificateIssueRequest,
    OpenMlsDeviceSigningKeyPair, FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
};
use facets_store::{
    NewLocalDeviceIdentityCertificateRecord, StoredLocalDeviceIdentityCertificateRecord,
};

pub use facets_runtime_foundation::runtime_foundation::local_authority_contracts::LocalCertifiedDeviceAuthority;

pub use facets_runtime_foundation::runtime_foundation::local_authority_contracts::LocalBackupSigningAuthority;

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn load_local_backup_signing_authority(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        state: LocalRuntimeState,
    ) -> Result<LocalBackupSigningAuthority, RuntimeStoreAccessError> {
        let record = self.load_local_device_identity_certificate_record_for_context(
            account_subject,
            device_id,
            device_binding_id,
            state,
        )?;
        let (account_binding_public_key, authority_generation) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let public_key = store
                .load_account_authority_binding_public_key(account_subject)
                .map_err(RuntimeStoreAccessError::from)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::InvalidSyncAuthority,
                    ),
                })?;
            let generation = store
                .load_account_authority_generation(account_subject)
                .map_err(RuntimeStoreAccessError::from)?;
            (public_key, generation)
        };
        let verified = facets_crypto::verify_device_identity_certificate(
            &record.device_identity_certificate_bytes,
            &account_binding_public_key,
            authority_generation,
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "device-authority",
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::diagnostics::runtime_mls_certificate_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })?;
        if verified.account_id != account_subject
            || verified.device_id != device_id
            || verified.device_binding_id != device_binding_id
            || verified.device_identity_public_key != record.device_identity_public_key
            || record.authority_generation != authority_generation
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        let signer = openmls_device_signing_key_pair_from_bytes(
            record.device_identity_private_key,
            record.device_identity_public_key,
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_BACKUP_SIGNER_PARSE,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })?;
        Ok(LocalBackupSigningAuthority::from_backup_signing_authority(
            signer,
            authority_generation,
            account_binding_public_key,
            record.device_identity_certificate_bytes,
        ))
    }

    pub fn load_local_certified_device_authority_for_participant(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        state: LocalRuntimeState,
    ) -> Result<LocalCertifiedDeviceAuthority, RuntimeStoreAccessError> {
        if participant_id.trim().is_empty() {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        self.ensure_local_device_context(account_subject, device_id, device_binding_id, state)?;
        let (account_binding_public_key, authority_generation) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let trusted_account_binding_public_key = store
                .load_account_authority_binding_public_key(account_subject)
                .map_err(RuntimeStoreAccessError::from)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::InvalidSyncAuthority,
                    ),
                })?;
            let authority_generation = store
                .load_account_authority_generation(account_subject)
                .map_err(RuntimeStoreAccessError::from)?;
            (trusted_account_binding_public_key, authority_generation)
        };
        let existing_certificate_record = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_local_device_identity_certificate_record(
                account_subject,
                device_id,
                device_binding_id,
            )
            .map_err(RuntimeStoreAccessError::from)?;
        if existing_certificate_record
            .as_ref()
            .is_some_and(|record| record.authority_generation > authority_generation)
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::InvalidSyncAuthority,
                ),
            });
        }

        let (
            device_identity_public_key,
            device_identity_private_key,
            should_save_certificate_record,
        ) = match existing_certificate_record {
            Some(certificate_record) => {
                if certificate_record.account_binding_public_key != account_binding_public_key {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state,
                        reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
                    });
                }
                (
                    certificate_record.device_identity_public_key,
                    certificate_record.device_identity_private_key,
                    certificate_record.authority_generation < authority_generation,
                )
            }
            None => {
                let device_identity_signer = generate_openmls_device_signing_key_pair()
                    .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_DEVICE_IDENTITY_SIGNER_GENERATE, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false); RuntimeStoreAccessError::SyncGateFailed {
                        state,
                        reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
                    } })?;
                let (device_identity_public_key, device_identity_private_key) =
                    export_openmls_device_signing_key_pair_bytes(&device_identity_signer);
                (
                    device_identity_public_key,
                    device_identity_private_key,
                    true,
                )
            }
        };
        let device_identity_signer = openmls_device_signing_key_pair_from_bytes(
            device_identity_private_key.clone(),
            device_identity_public_key.clone(),
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_DEVICE_IDENTITY_SIGNER_PARSE,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })?;
        let device_identity_certificate_bytes = {
            let local_root_guard = self.host_vault_material.lock().map_err(|std::sync::PoisonError { .. }| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::HostLocalRoot(
                            crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::HostMaterialUnavailable,
                        ),
                    ),
                }
            })?;
            let local_root =
                local_root_guard
                    .as_ref()
                    .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                        state,
                        reason: crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::HostLocalRoot(
                                crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::LocalUnlockRequired,
                            ),
                        ),
                    })?;
            if account_binding_public_key_bytes(local_root) != account_binding_public_key {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::InvalidSyncAuthority,
                    ),
                });
            }
            issue_device_identity_certificate(
                local_root,
                DeviceIdentityCertificateIssueRequest {
                    account_id: account_subject.to_string(),
                    device_id: device_id.to_string(),
                    device_binding_id: device_binding_id.to_string(),
                    device_identity_public_key: device_identity_public_key.clone(),
                    authority_generation,
                    algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                    reserved_attestation: Vec::new(),
                },
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "device-authority",
                    crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                    crate::diagnostics::runtime_mls_certificate_error_class(&error),
                    false,
                );
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
                }
            })?
        };

        if should_save_certificate_record {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .save_local_device_identity_certificate_record(
                    NewLocalDeviceIdentityCertificateRecord {
                        account_subject: account_subject.to_string(),
                        device_id: device_id.to_string(),
                        device_binding_id: device_binding_id.to_string(),
                        account_binding_public_key: account_binding_public_key.clone(),
                        authority_generation,
                        device_identity_public_key,
                        device_identity_private_key,
                        device_identity_certificate_bytes: device_identity_certificate_bytes
                            .clone(),
                    },
                )
                .map_err(RuntimeStoreAccessError::from)?;
        }

        let fresh_leaf_signer = generate_openmls_device_signing_key_pair().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_DEVICE_LEAF_SIGNER_GENERATE,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })?;
        let fresh_leaf_certificate_bytes = issue_mls_leaf_certificate(
            &device_identity_signer,
            MlsLeafCertificateIssueRequest {
                device_identity_public_key: device_identity_signer.public_key().to_vec(),
                mls_leaf_signing_public_key: fresh_leaf_signer.public_key().to_vec(),
                participant_id: participant_id.to_string(),
                authority_generation,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            },
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "device-authority",
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::diagnostics::runtime_mls_certificate_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })?;
        Ok(
            LocalCertifiedDeviceAuthority::from_verified_device_authority_material(
                fresh_leaf_signer.public_key().to_vec(),
                fresh_leaf_signer,
                device_identity_signer,
                authority_generation,
                device_identity_certificate_bytes,
                fresh_leaf_certificate_bytes,
            ),
        )
    }

    fn load_local_device_identity_certificate_record_for_context(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        state: LocalRuntimeState,
    ) -> Result<StoredLocalDeviceIdentityCertificateRecord, RuntimeStoreAccessError> {
        self.ensure_local_device_context(account_subject, device_id, device_binding_id, state)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        store
            .load_local_device_identity_certificate_record(
                account_subject,
                device_id,
                device_binding_id,
            )
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            })
    }

    pub fn load_local_device_authority_signer(
        &self,
        account_subject: &str,
        device_binding_id: &str,
        scope_id: &facets_sync::ScopeId,
        state: LocalRuntimeState,
    ) -> Result<(Vec<u8>, OpenMlsDeviceSigningKeyPair), RuntimeStoreAccessError> {
        self.ensure_local_device_binding_context(account_subject, device_binding_id, state)?;
        let epoch = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_latest_sync_keying_epoch(scope_id, facets_sync::SPACE_AUTHORITY_STREAM_ID)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            })?;
        let signer = facets_crypto::openmls_own_leaf_signer(&epoch.epoch)
            .inspect_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "device-authority",
                    crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                    crate::diagnostics::runtime_envelope_crypto_error_class(error),
                    false,
                );
            })
            .map_err(|error| own_leaf_signer_unavailable(state, error))?;
        Ok((signer.public_key().to_vec(), signer))
    }

    fn ensure_local_device_context(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        state: LocalRuntimeState,
    ) -> Result<(), RuntimeStoreAccessError> {
        if account_subject.trim().is_empty()
            || device_id.trim().is_empty()
            || device_binding_id.trim().is_empty()
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        if matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error) {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                },
            )?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        if binding.account_id != account_subject {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            });
        }
        let context = self.host.current_security_context().map_err(|error| {
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            }
        })?;
        if context.device_binding_id != device_binding_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        let current_device_id = self.current_local_device_id_for_state(account_subject, state)?;
        if current_device_id != device_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        Ok(())
    }

    pub fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: LocalRuntimeState,
    ) -> Result<String, RuntimeStoreAccessError> {
        let bootstrap = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_local_account_bootstrap_record(account_subject)
            .map_err(RuntimeStoreAccessError::from)?;
        if let Some(bootstrap) = bootstrap {
            if !bootstrap.device_id.trim().is_empty() {
                return Ok(bootstrap.device_id);
            }
        }
        Err(RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
        })
    }

    fn ensure_local_device_binding_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
        state: LocalRuntimeState,
    ) -> Result<(), RuntimeStoreAccessError> {
        if account_subject.trim().is_empty() || device_binding_id.trim().is_empty() {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        if matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error) {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                },
            )?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        if binding.account_id != account_subject {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            });
        }
        let context = self.host.current_security_context().map_err(|error| {
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            }
        })?;
        if context.device_binding_id != device_binding_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            });
        }
        Ok(())
    }
}

fn own_leaf_signer_unavailable(
    state: LocalRuntimeState,
    _: facets_crypto::EnvelopeCryptoError,
) -> RuntimeStoreAccessError {
    RuntimeStoreAccessError::SyncGateFailed {
        state,
        reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
    }
}
