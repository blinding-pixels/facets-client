use crate::StoreError;
use crate::{
    NewTrustPin, StoredTrustPinAlarmEvent, StoredTrustPinEntry, TrustDependentOperationsRefusal,
    TrustPinProvenance, TrustPinStoreError, TrustPinWriteOutcome,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait TrustPinStore: Send {
    fn local_trust_decisions(
        &mut self,
        owner_account_subject: &str,
    ) -> Result<crate::TrustDecisionsContents, crate::StoreError>;

    fn apply_trust_decisions(
        &mut self,
        owner_account_subject: &str,
        contents: &crate::TrustDecisionsContents,
    ) -> Result<(), crate::TrustPinStoreError>;

    fn introduce_or_confirm_trust_pin(
        &mut self,
        pin: NewTrustPin,
    ) -> Result<TrustPinWriteOutcome, TrustPinStoreError>;

    fn reapprove_quarantined_trust_pin(
        &mut self,
        pin: NewTrustPin,
    ) -> Result<StoredTrustPinEntry, TrustPinStoreError>;

    fn record_manual_verification_trust_pin(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
        entry_id: String,
        expected_active_entry_id: &str,
        expected_account_binding_public_key: &[u8],
        provenance: TrustPinProvenance,
    ) -> Result<StoredTrustPinEntry, TrustPinStoreError>;

    fn load_active_trust_pin(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Option<StoredTrustPinEntry>, StoreError>;

    fn load_active_trust_pins_for_owner(
        &mut self,
        owner_account_subject: &str,
    ) -> Result<Vec<StoredTrustPinEntry>, StoreError>;

    fn load_trust_pin_history(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustPinEntry>, StoreError>;

    fn load_trust_pin_alarm_events(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustPinAlarmEvent>, StoreError>;

    fn ensure_trust_dependent_operations_allowed(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<(), TrustDependentOperationsRefusal>;

    #[cfg(feature = "test-support")]
    fn test_fixture_make_trust_pin_reads_unavailable(&mut self) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }

    #[cfg(feature = "test-support")]
    fn test_fixture_fail_trust_pin_writes(&mut self) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }
}
}
