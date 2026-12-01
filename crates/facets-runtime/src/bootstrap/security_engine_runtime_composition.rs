use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::FacetsRuntime;
use facets_runtime_security_engine::{RuntimeSecurityEngine, SecurityEngineRuntimeHost};

impl FacetsRuntime {
    pub fn security_engine(&self) -> RuntimeSecurityEngine<'_, Self> {
        RuntimeSecurityEngine::new(
            self.authority.gate(),
            &self.store,
            &self.security,
            &self.manual_verification_sessions,
            self,
        )
    }
}

impl SecurityEngineRuntimeHost for FacetsRuntime {
    fn confirm_manual_verification_user_presence(
        &self,
        challenge: crate::ManualVerificationUserPresenceChallenge,
    ) -> Result<crate::ManualVerificationUserPresenceReceipt, crate::AccountProviderError> {
        self.account_provider
            .confirm_manual_verification_user_presence(challenge)
    }
    fn verify_platform_unlock_proof(
        &self,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
        purpose: crate::RuntimePlatformUnlockPurpose,
    ) -> Result<(), RuntimeCommandReport> {
        self.account()
            .verify_platform_unlock_proof(request, response, purpose)
    }
    fn account_unavailable(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> RuntimeCommandReport {
        self.account().account_unavailable(reason)
    }
}

pub(crate) struct RuntimeSecurityPolicyComposition;
impl facets_runtime_security_engine::SecurityEnginePolicyHost for RuntimeSecurityPolicyComposition {
    fn verify_archived_identity_assertion(&self, store: &mut dyn crate::LocalRuntimeStore, assertion_bytes: &[u8], existing_pin_generation: Option<u64>) -> Result<facets_crypto::VerifiedIdentityAssertion, facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError>{
        crate::identity::clerk_jwks_trust::verify_archived_identity_assertion(
            store,
            assertion_bytes,
            existing_pin_generation,
        )
    }
    fn identity_assertion_verification_diagnostic(
        &self,
        error: &facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
    ) -> (crate::RuntimeDiagnosticErrorClass, bool) {
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::identity_assertion_verification_diagnostic(error)
    }
    fn vault_root_wrap_from_metadata(
        &self,
        metadata: facets_crypto::VaultWrapMetadata,
        wrapped_root: facets_crypto::WrappedLocalRoot,
        recovery_root_binding_mac: Option<Vec<u8>>,
    ) -> facets_store::NewVaultRootWrap {
        facets_runtime_account::vault_root_wrap_from_metadata(
            metadata,
            wrapped_root,
            recovery_root_binding_mac,
        )
    }
    fn bootstrap_record_from_snapshot(
        &self,
        snapshot: &facets_store::StoredLocalAccountBootstrapRecord,
    ) -> facets_store::NewLocalAccountBootstrapRecord {
        facets_runtime_account::bootstrap_record_from_snapshot(snapshot)
    }
    fn set_unlock_key_binding_fields(
        &self,
        record: &mut facets_store::NewLocalAccountBootstrapRecord,
        created_key: &facets_crypto::PlatformUnlockKeyCreation,
        signed_binding: facets_crypto::SignedAccountBindingStatement,
        binding_created_at_unix_ms: u64,
    ) {
        facets_runtime_account::set_unlock_key_binding_fields(
            record,
            created_key,
            signed_binding,
            binding_created_at_unix_ms,
        )
    }
}
