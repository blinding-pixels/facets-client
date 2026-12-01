use crate::StoreError;
use crate::{NewTrustRecoveryNotice, StoredTrustRecoveryNotice};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait TrustRecoveryNoticeStore: Send {
    fn save_trust_recovery_notice(
        &mut self,
        notice: NewTrustRecoveryNotice,
    ) -> Result<StoredTrustRecoveryNotice, StoreError>;

    fn load_trust_recovery_notices(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustRecoveryNotice>, StoreError>;
}
}
