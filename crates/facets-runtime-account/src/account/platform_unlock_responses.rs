use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{
    RuntimePlatformUnlockKeyCreateRequest, RuntimePlatformUnlockProofRequest,
    RuntimePlatformUnlockPurpose, RuntimePlatformUnlockUnwrapRequest,
    RuntimeRecoveryBootstrapInput, RuntimeRecoveryPhraseFreshProof,
};
use facets_crypto::{
    platform_unlock_key_creation_from_response, platform_unlock_unwrap_from_response,
    VaultProviderFailure,
};

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub(crate) fn account_security_failure_public_class(
        &self,
        failure: facets_runtime_foundation::SecurityFailure,
    ) -> crate::RuntimeDiagnosticErrorClass {
        let failure = failure.record_deferred_diagnostic(Some(self.diagnostics));
        if !failure.diagnostic_already_recorded() {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                failure.security_failure_diagnostic_class(),
                false,
            );
        }
        failure.code().security_failure_code_public_class()
    }

    pub(crate) fn platform_unlock_failure_report(
        &self,
        failure: VaultProviderFailure,
    ) -> RuntimeCommandReport {
        let cause = failure.diagnostic_class();
        let diagnostic = crate::diagnostics::runtime_vault_provider_diagnostic_class(cause);
        self.diagnostics.record_runtime_local_failure(
            "native-account-ceremony",
            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
            diagnostic,
            false,
        );
        let reason = if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseIo |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseSyntax |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseEof |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseIo |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseSyntax |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseEof |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseIo |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseSyntax |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseEof |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedKeyIdMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidByte |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLength |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLastSymbol |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidPadding |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyLengthInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyPrefixInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyCurveInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerKeyIdMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidByte |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLength |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLastSymbol |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidPadding
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_RESPONSE_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidByte |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLength |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLastSymbol |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidPadding |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyLengthInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyPrefixInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyCurveInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockRetainedPublicKeyCurveInvalid
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdTooLong |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdControlCharacter
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_MISSING
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapProviderKindMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPortabilityMismatch
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_KIND_MISMATCH
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonIo |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonSyntax |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonEof
        ) {
            crate::RuntimeDiagnosticErrorClass::WRAP_METADATA_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProofPeerMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PROOF_MISMATCH
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextReadPoisoned |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextWritePoisoned
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_STATE_UNAVAILABLE
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextAccountRequired |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextDeviceRequired
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_CONTEXT_REQUIRED
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProvisionAccountMismatch |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapAccountMismatch
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_ACCOUNT_MISMATCH
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderContext |
            facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderProvision |
            facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderUnwrap
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::WrapEncryptKeyUnavailable |
            facets_crypto::VaultProviderDiagnosticClass::WrapDecryptKeyUnavailable
        ) {
            crate::RuntimeDiagnosticErrorClass::WRAP_KEY_UNAVAILABLE
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::WrappedRootHeaderTruncated |
            facets_crypto::VaultProviderDiagnosticClass::WrappedRootLengthInvalid
        ) {
            crate::RuntimeDiagnosticErrorClass::WRAPPED_ROOT_SHAPE_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonIo |
            facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonSyntax |
            facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonData |
            facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonEof |
            facets_crypto::VaultProviderDiagnosticClass::WrapPlatformKeyIdMissing |
            facets_crypto::VaultProviderDiagnosticClass::WrapPlatformEphemeralKeyMissing |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidByte |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLength |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLastSymbol |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidPadding |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyLengthInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyPrefixInvalid |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyCurveInvalid |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataVaultIdBlank |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataWrapIdMismatch |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataGenerationZero |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonIo |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonSyntax |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonData |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonEof
        ) {
            crate::RuntimeDiagnosticErrorClass::WRAP_METADATA_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingMacCreateKeyUnavailable |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingMacVerifyKeyUnavailable
        ) {
            crate::RuntimeDiagnosticErrorClass::RECOVERY_WRAP_BINDING_KEY_UNAVAILABLE
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingProviderKindMismatch |
            facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingPortabilityMismatch
        ) {
            crate::RuntimeDiagnosticErrorClass::RECOVERY_WRAP_BINDING_CONTEXT_INVALID
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataLineageMissing
        ) {
            crate::RuntimeDiagnosticErrorClass::VAULT_BINDING_MISMATCH
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageUnwrapPoisoned |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageCreatedKeyPoisoned |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeCreatedKeyPoisoned |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeUnwrapPoisoned
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGING_UNAVAILABLE
        } else if matches!(cause,
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedDerivationMissing |
            facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedPeerMismatch
        ) {
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_REQUIRED
        } else {
            diagnostic
        };
        self.account_unavailable(reason)
    }

    pub fn vault_unlock_with_platform_unlock_response(
        &self,
        request: &RuntimePlatformUnlockUnwrapRequest,
        response: &[u8],
    ) -> RuntimeCommandReport {
        match platform_unlock_unwrap_from_response(response, request.wrap_peer()) {
            Ok(derivation) => self.host.vault_unlock_with_platform_unlock_derivation(
                derivation,
                request.unwrap_lock_fence(),
            ),
            Err(failure) => self.platform_unlock_failure_report(failure),
        }
    }

    pub fn complete_local_account_unlock_key_binding_from_response(
        &self,
        request: &RuntimePlatformUnlockKeyCreateRequest,
        response: &[u8],
    ) -> RuntimeCommandReport {
        match platform_unlock_key_creation_from_response(response, request.created_key_id()) {
            Ok(created_key) => self.complete_local_account_unlock_key_binding_within_lock_fence(
                created_key,
                request.creation_lock_fence(),
            ),
            Err(failure) => self.platform_unlock_failure_report(failure),
        }
    }

    pub fn recovery_bootstrap_input_from_unlock_key_response<W>(
        &self,
        words: &[(usize, W)],
        request: RuntimePlatformUnlockKeyCreateRequest,
        response: &[u8],
    ) -> Result<RuntimeRecoveryBootstrapInput, RuntimeCommandReport>
    where
        W: AsRef<str>,
    {
        self.bootstrap_input_from_unlock_key_response(request, response, || {
            super::status::recovery_phrase_source(self.diagnostics, words)
        })
    }

    pub fn device_link_bootstrap_input_from_unlock_key_response(
        &self,
        request: RuntimePlatformUnlockKeyCreateRequest,
        response: &[u8],
    ) -> Result<RuntimeRecoveryBootstrapInput, RuntimeCommandReport> {
        self.bootstrap_input_from_unlock_key_response(request, response, || {
            let payload = self
                .take_device_link_payload()
                .map_err(|failure| failure.diagnostic_class())?;
            Ok(
                facets_runtime_foundation::RecoveryBootstrapSource::LinkedDevice {
                    payload,
                    device_name: super::device_list::this_device_name(),
                },
            )
        })
    }

    fn bootstrap_input_from_unlock_key_response(
        &self,
        request: RuntimePlatformUnlockKeyCreateRequest,
        response: &[u8],
        source: impl FnOnce() -> Result<
            facets_runtime_foundation::RecoveryBootstrapSource,
            crate::RuntimeDiagnosticErrorClass,
        >,
    ) -> Result<RuntimeRecoveryBootstrapInput, RuntimeCommandReport> {
        let created_key =
            platform_unlock_key_creation_from_response(response, request.created_key_id())
                .map_err(|failure| self.platform_unlock_failure_report(failure))?;
        let source = source().map_err(|reason| self.account_unavailable(reason))?;
        RuntimeRecoveryBootstrapInput::for_unlock_key(source, created_key, request)
            .map_err(|reason| self.account_unavailable(reason))
    }

    pub fn recovery_phrase_fresh_proof_from_platform_unlock_response(
        &self,
        request: RuntimePlatformUnlockProofRequest,
        response: &[u8],
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        self.mint_platform_unlock_fresh_proof(
            request,
            response,
            RuntimePlatformUnlockPurpose::RevealRecoveryPhrase,
        )
    }

    pub fn space_deletion_fresh_proof_from_platform_unlock_response(
        &self,
        challenge: crate::RuntimeFreshProofChallenge,
        request: RuntimePlatformUnlockProofRequest,
        response: &[u8],
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        let proof = self.mint_platform_unlock_fresh_proof(
            request,
            response,
            RuntimePlatformUnlockPurpose::DeleteSpace,
        )?;
        self.bind_fresh_proof_to_challenge(proof, challenge)
    }

    pub fn prepare_account_delete_fresh_proof(
        &self,
        client_mutation_id: &str,
    ) -> Result<crate::RuntimeFreshProofChallenge, RuntimeCommandReport> {
        Ok(crate::RuntimeFreshProofChallenge::for_fresh_proof_purpose(
            self.account_delete_fresh_proof_purpose(client_mutation_id)?,
            self.recovery_phrase_sessions.reveal_proof_epoch(),
        ))
    }

    pub fn account_delete_fresh_proof_purpose(
        &self,
        client_mutation_id: &str,
    ) -> Result<crate::RuntimeFreshProofPurpose, RuntimeCommandReport> {
        let binding = match self.authority.lock_account_binding() {
            Ok(binding) => binding.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        };
        let binding = binding.ok_or_else(|| {
            self.account_unavailable(crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED)
        })?;
        Ok(crate::RuntimeFreshProofPurpose::DeleteAccount {
            account_id: binding.account_id,
            device_id: binding.device_id,
            vault_id: binding.vault_id,
            client_mutation_id: client_mutation_id.to_string(),
        })
    }

    pub fn account_deletion_fresh_proof_from_platform_unlock_response(
        &self,
        challenge: crate::RuntimeFreshProofChallenge,
        request: RuntimePlatformUnlockProofRequest,
        response: &[u8],
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        let proof = self.mint_platform_unlock_fresh_proof(
            request,
            response,
            RuntimePlatformUnlockPurpose::DeleteAccount,
        )?;
        self.bind_fresh_proof_to_challenge(proof, challenge)
    }

    pub fn account_deletion_fresh_proof_from_recovery_phrase<W: AsRef<str>>(
        &self,
        challenge: crate::RuntimeFreshProofChallenge,
        words: &[(usize, W)],
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        let _guard = self.reserve_fresh_proof_read()?;
        let words = crate::normalized_restore_phrase(words).map_err(|failure| {
            self.diagnostics.record_runtime_local_failure(
                "recovery-phrase-account-deletion",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::diagnostics::runtime_vault_provider_diagnostic_class(
                    failure.diagnostic_class(),
                ),
                false,
            );
            self.account_unavailable(crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_INCOMPLETE)
        })?;
        self.host
            .account_verify_recovery_phrase_with_committed_wrap(self.vault_bootstrap_store, words)
            .map_err(|failure| {
                self.account_unavailable(self.account_security_failure_public_class(failure))
            })?;
        let proof = RuntimeRecoveryPhraseFreshProof::verified_recovery_phrase(
            self.recovery_phrase_sessions.reveal_proof_epoch(),
        );
        self.bind_fresh_proof_to_challenge(proof, challenge)
    }

    fn bind_fresh_proof_to_challenge(
        &self,
        proof: RuntimeRecoveryPhraseFreshProof,
        challenge: crate::RuntimeFreshProofChallenge,
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        let (purpose, epoch) = challenge.into_fresh_proof_inputs();
        if !proof.is_current_for_epoch(epoch) {
            return Err(
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED)
            );
        }
        Ok(proof.with_verified_fresh_proof_purpose(purpose))
    }

    fn reserve_fresh_proof_read(
        &self,
    ) -> Result<crate::runtime_authority::StoreAccessTicket, RuntimeCommandReport> {
        let generation = self.authority.store_access_generation();
        self.authority
            .enter_store_access_in_generation(generation)
            .ok_or_else(|| {
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY)
            })
    }

    fn mint_platform_unlock_fresh_proof(
        &self,
        request: RuntimePlatformUnlockProofRequest,
        response: &[u8],
        purpose: RuntimePlatformUnlockPurpose,
    ) -> Result<RuntimeRecoveryPhraseFreshProof, RuntimeCommandReport> {
        let _guard = self.reserve_fresh_proof_read()?;
        self.verify_platform_unlock_proof(request, response, purpose)?;
        Ok(
            RuntimeRecoveryPhraseFreshProof::verified_platform_unlock_key(
                self.recovery_phrase_sessions.reveal_proof_epoch(),
            ),
        )
    }
}
