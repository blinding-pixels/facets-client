use super::{MlsRuntimeHost, RuntimeMls};
use crate::MlsArtifactReceiveError;
use facets_crypto::validate_openmls_commit;
use facets_runtime_foundation::runtime_foundation::spaces_mls_artifact_receive_contracts::report_mls_artifact_receive_failure;
use facets_runtime_foundation::ReceivedCommitAuthorizationError;
use facets_store::StoreError;

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn removal_cutoff_for_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<
        facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::RemovalCommitCutoff,
        crate::MlsArtifactReceiveError,
    >{
        let previous_epoch =
            artifact
                .epoch
                .checked_sub(1)
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::NumericRange { field: facets_store::StoreNumericField::MlsRemovalCommitCutoffRemovalCutoffForCommitCheckEpoch, prior_cause: None }.into(),
                ))?;
        let current_group = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_sync_mls_group_epoch(scope_id, previous_epoch)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ))?
            .group;
        let validated =
            validate_openmls_commit(&current_group, &artifact.payload).map_err(|error| {
                MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::RemovalCommitValidate(error),
                )
            })?;
        self.host
            .authorize_received_openmls_removals(
                scope_id,
                stream_id,
                previous_epoch,
                validated.removal_proposals(),
                validated.closure(),
            )
            .map_err(|error| match error {
                ReceivedCommitAuthorizationError::Store(error) => {
                    MlsArtifactReceiveError::Store(error.into())
                }
                ReceivedCommitAuthorizationError::Denied => MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::RemovalAuthorizationDenied,
                ),
                ReceivedCommitAuthorizationError::ClosureDenied => {
                    MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(
                        crate::RuntimeDiagnosticErrorClass::SPACE_CLOSURE_AUTHORIZATION_DENIED,
                    ))
                }
            })
            .inspect_err(|error| {
                report_mls_artifact_receive_failure(
                    self.diagnostics,
                    crate::RuntimeDiagnosticStage::REMOVAL_AUTHORIZATION,
                    error,
                )
            })?;
        let heads = self
            .validate_removal_manifest_from_authority(
                scope_id,
                stream_id,
                previous_epoch,
                artifact,
                validated.removal_proposals(),
                validated.closure(),
            )
            .inspect_err(|error| {
                report_mls_artifact_receive_failure(
                    self.diagnostics,
                    crate::RuntimeDiagnosticStage::REMOVAL_MANIFEST_VALIDATION,
                    error,
                )
            })?;
        let removes_this_device =
            self.removal_removes_this_device(scope_id, stream_id, validated.removal_proposals())?;
        drop(validated);
        Ok(
            facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::RemovalCommitCutoff {
                frozen_heads: heads,
                removes_this_device,
            },
        )
    }

    pub(crate) fn removal_removes_this_device(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
    ) -> Result<bool, MlsArtifactReceiveError> {
        Ok(self
            .own_device_signing_key(scope_id, stream_id)?
            .is_some_and(|own| {
                removals
                    .iter()
                    .any(|removal| removal.removed_mls_signature_key == own)
            }))
    }

    fn own_device_signing_key(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<Vec<u8>>, MlsArtifactReceiveError> {
        let Ok((binding, _)) = self.host.space_grant_authority_context() else {
            return Ok(None);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
            })?;
        let Some(grant) = store
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
        else {
            return Ok(None);
        };
        Ok(store
            .load_sync_authority_state(scope_id, stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .and_then(|state| {
                state
                    .authority
                    .devices
                    .into_iter()
                    .find(|device| {
                        device.participant_id == grant.participant_id
                            && device.device_id == grant.space_device_label
                    })
                    .map(|device| device.signing_public_key)
            }))
    }
    pub fn validate_removal_manifest_from_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        previous_epoch: u64,
        artifact: &facets_sync::StoredMlsArtifact,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
        closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    ) -> Result<Vec<facets_sync::ScopeFrozenRelayHead>, MlsArtifactReceiveError> {
        if !facets_authority_judge::removal_manifest::removal_manifest_requires_authority(
            artifact, removals, closure,
        )
        .map_err(|error| removal_manifest_receive_error(self.diagnostics, error))?
        {
            return Ok(Vec::new());
        }
        let authority = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(|error| MlsArtifactReceiveError::Store(facets_runtime_foundation::RuntimeStoreAccessError::Store(error)))?
            .load_sync_authority_state(scope_id, stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ))?
            .authority;

        let authorship = match artifact.removal_manifest.as_ref() {
            Some(manifest) => {
                let pre_removal_group = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                    .map_err(|error| {
                        MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
                    })?
                    .load_sync_mls_group_epoch(scope_id, previous_epoch)
                    .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
                let pre_removal_epoch_key = pre_removal_group
                    .ok_or(PreRemovalEpochKeyUnavailable::GroupStateMissing)
                    .and_then(|group| {
                        facets_crypto::space_document_epoch_key_from_canonical_state(&group.group)
                            .inspect_err(|error| {
                                self.diagnostics.record_runtime_local_failure(
                                    "mls-artifact-receive",
                                    crate::RuntimeDiagnosticStage::REMOVAL_MANIFEST_VALIDATION,
                                    crate::diagnostics::runtime_envelope_crypto_error_class(error),
                                    false,
                                );
                            })
                            .map_err(PreRemovalEpochKeyUnavailable::from)
                    })
                    .map_err(PreRemovalEpochKeyUnavailable::into_receive_error)?;
                match facets_crypto::open_removal_manifest_authorship(
                    &pre_removal_epoch_key,
                    &manifest.public_fields(),
                    &manifest.sealed_authorship,
                )
                .map_err(UnverifiableRemovalManifestAuthorship::from)
                .and_then(|plaintext| {
                    serde_json::from_slice::<facets_sync::RemovalManifestAuthorship>(&plaintext)
                        .map_err(UnverifiableRemovalManifestAuthorship::from)
                }) {
                    Ok(authorship) => Some(authorship),
                    Err(UnverifiableRemovalManifestAuthorship) => None,
                }
            }
            None => None,
        };
        facets_authority_judge::removal_manifest::validate_removal_manifest(
            &facets_authority_judge::removal_manifest::RemovalManifestAuthority {
                space_id: authority.space_id,
                accepted_epoch: authority.accepted_epoch,
                devices: authority.devices.into_iter().map(facets_runtime_foundation::runtime_foundation::sync_authority_mapping::map_store_device_to_sync).collect(),
            }, scope_id, stream_id, previous_epoch, artifact, removals, closure, authorship.as_ref(),
        ).map_err(|error| removal_manifest_receive_error(self.diagnostics, error))
    }
}
enum PreRemovalEpochKeyUnavailable {
    GroupStateMissing,
    Derivation,
}

impl From<facets_crypto::EnvelopeCryptoError> for PreRemovalEpochKeyUnavailable {
    fn from(_: facets_crypto::EnvelopeCryptoError) -> Self {
        Self::Derivation
    }
}

impl PreRemovalEpochKeyUnavailable {
    fn into_receive_error(self) -> MlsArtifactReceiveError {
        let class = match self {
            Self::GroupStateMissing | Self::Derivation => {
                crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_EPOCH_KEY_UNAVAILABLE
            }
        };
        MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(class))
    }
}

struct UnverifiableRemovalManifestAuthorship;

impl From<facets_crypto::DocumentEpochEnvelopeError> for UnverifiableRemovalManifestAuthorship {
    fn from(_: facets_crypto::DocumentEpochEnvelopeError) -> Self {
        Self
    }
}

impl From<serde_json::Error> for UnverifiableRemovalManifestAuthorship {
    fn from(_: serde_json::Error) -> Self {
        Self
    }
}

fn removal_manifest_receive_error(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    error: facets_authority_judge::removal_manifest::RemovalManifestError,
) -> MlsArtifactReceiveError {
    use facets_authority_judge::removal_manifest::RemovalManifestError;
    let class = match error {
        RemovalManifestError::AuthorityEpoch => {
            return MlsArtifactReceiveError::Store(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into())
        }
        RemovalManifestError::NumericRange => {
            return MlsArtifactReceiveError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::MlsRemovalCommitCutoffRemovalManifestReceiveErrorCheckRange, prior_cause: None }.into())
        }
        RemovalManifestError::Unexpected => {
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_UNEXPECTED
        }
        RemovalManifestError::Missing => {
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_MISSING
        }
        RemovalManifestError::BindingInvalid => {
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_BINDING_INVALID
        }
        RemovalManifestError::SenderInvalid => {
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_SENDER_INVALID
        }
        RemovalManifestError::SignatureInvalid => {
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_SIGNATURE_INVALID
        }
        RemovalManifestError::SignatureVerification(cause) => {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::REMOVAL_MANIFEST_VALIDATION,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_REMOVAL_MANIFEST_SIGNATURE_VERIFY,
                crate::diagnostics::runtime_envelope_crypto_error_class(&cause),
                false,
            );
            crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_SIGNATURE_INVALID
        }
    };
    MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(class))
}
