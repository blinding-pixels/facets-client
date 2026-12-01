use crate::StoreError;
use crate::{NewClerkKeyHistoryEntry, StoredClerkJwkFromHistory, StoredClerkKeyHistoryEntry};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait ClerkKeyHistoryStore: Send {
    fn append_direct_clerk_key_history_entry(
        &mut self,
        entry: NewClerkKeyHistoryEntry,
    ) -> Result<StoredClerkKeyHistoryEntry, StoreError>;

    fn load_directly_trusted_clerk_key_history(
        &mut self,
        limit: usize,
    ) -> Result<Vec<NewClerkKeyHistoryEntry>, StoreError>;

    fn lookup_clerk_jwks_by_issuer_and_kid(
        &mut self,
        issuer_url: &str,
        kid: &str,
    ) -> Result<Vec<StoredClerkJwkFromHistory>, StoreError>;

    fn verify_clerk_jwks_snapshot_sha256(
        &mut self,
        entry_id: &str,
        presented_jwks_snapshot_sha256: &str,
    ) -> Result<bool, StoreError>;
}
}
