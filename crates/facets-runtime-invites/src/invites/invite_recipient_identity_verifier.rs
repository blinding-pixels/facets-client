use facets_crypto::VerifiedIdentityAssertion;
use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::{
    ArchivedIdentityAssertionVerificationError, ClerkJwksTrustError,
};
pub trait InviteRecipientIdentityVerifier: Send + Sync + 'static {
    fn verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
        &self,
        assertion_bytes: &[u8],
    ) -> Result<VerifiedIdentityAssertion, ArchivedIdentityAssertionVerificationError>;
    fn verify_archived_identity_assertion_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        assertion_bytes: &[u8],
        existing_pin_generation: Option<u64>,
    ) -> Result<VerifiedIdentityAssertion, ArchivedIdentityAssertionVerificationError>;
    fn verify_and_archive_identity_assertion_from_clerk(
        &self,
        assertion_bytes: &[u8],
        expected_issuer_url: &str,
        key_history_entry_id: &str,
        presented_jwks_snapshot_bytes: &[u8],
        directly_fetched_jwks_snapshot_bytes: &[u8],
        captured_at_unix_ms: u64,
    ) -> Result<VerifiedIdentityAssertion, ClerkJwksTrustError>;
}
