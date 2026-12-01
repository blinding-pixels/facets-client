use crate::StoreError;
use facets_crypto::AccountSealedRecordKind;

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait AccountRecordContentsStore: Send {
    fn own_device_sign_out_owed(&mut self, device_id: &str) -> Result<bool, StoreError>;

    fn load_recovery_phrase_public_key(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError>;

    fn save_recovery_phrase_public_key(
        &mut self,
        account_subject: &str,
        public_key: &[u8],
    ) -> Result<(), StoreError>;

    fn load_account_record_contents(
        &mut self,
        kind: AccountSealedRecordKind,
    ) -> Result<Option<String>, StoreError>;

    fn save_account_record_contents(
        &mut self,
        kind: AccountSealedRecordKind,
        contents: &str,
        publication_owed: bool,
    ) -> Result<(), StoreError>;

    fn own_device_removal(
        &mut self,
        device_id: &str,
        device_list: &str,
        retired_wake_address: &str,
    ) -> Result<(), StoreError>;

    fn save_merged_device_list(
        &mut self,
        device_list: &str,
        retired_wake_addresses: &[String],
    ) -> Result<(), StoreError>;

    fn save_device_signed_out(
        &mut self,
        device_id: &str,
        device_list: &str,
    ) -> Result<(), StoreError>;
}
}
