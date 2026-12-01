use crate::StoreError;
use crate::{
    NewIdentityAssertionPublicationIntent, PendingLinkCountersignature,
    StoredIdentityAssertionPublicationState,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait IdentityAssertionPublicationStore: Send {
    fn ensure_identity_assertion_publication_intent(
        &mut self,
        intent: NewIdentityAssertionPublicationIntent,
    ) -> Result<StoredIdentityAssertionPublicationState, StoreError>;

    fn load_identity_assertion_publication_state(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError>;

    fn mark_identity_assertion_publication_failed(
        &mut self,
        account_subject: &str,
        reason: &str,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<StoredIdentityAssertionPublicationState, StoreError>;

    fn mark_identity_assertion_publication_published(
        &mut self,
        account_subject: &str,
        sent_link_challenge_id: Option<&str>,
        sent_compact_jws_token: Option<&str>,
    ) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError>;

    fn record_pending_link_countersignature_request(
        &mut self,
        account_subject: &str,
        pending: &PendingLinkCountersignature,
    ) -> Result<(), StoreError>;

    fn record_link_minted_countersignature(
        &mut self,
        account_subject: &str,
        link_challenge_id: &str,
        compact_jws_token: &str,
    ) -> Result<(), StoreError>;

}
}
