use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError;

pub trait SecurityEnginePolicyHost: Send + Sync + 'static {
    fn verify_archived_identity_assertion(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        assertion_bytes: &[u8],
        existing_pin_generation: Option<u64>,
    ) -> Result<facets_crypto::VerifiedIdentityAssertion, ArchivedIdentityAssertionVerificationError>;
    fn identity_assertion_verification_diagnostic(
        &self,
        error: &ArchivedIdentityAssertionVerificationError,
    ) -> (crate::RuntimeDiagnosticErrorClass, bool);
    fn vault_root_wrap_from_metadata(
        &self,
        metadata: facets_crypto::VaultWrapMetadata,
        wrapped_root: facets_crypto::WrappedLocalRoot,
        recovery_root_binding_mac: Option<Vec<u8>>,
    ) -> facets_store::NewVaultRootWrap;
    fn bootstrap_record_from_snapshot(
        &self,
        snapshot: &facets_store::StoredLocalAccountBootstrapRecord,
    ) -> facets_store::NewLocalAccountBootstrapRecord;
    fn set_unlock_key_binding_fields(
        &self,
        record: &mut facets_store::NewLocalAccountBootstrapRecord,
        created_key: &facets_crypto::PlatformUnlockKeyCreation,
        signed_binding: facets_crypto::SignedAccountBindingStatement,
        binding_created_at_unix_ms: u64,
    ) -> ();
}
