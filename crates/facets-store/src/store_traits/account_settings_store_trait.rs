use crate::{NewShellMutationLedgerEntry, StoreError, StoredAccountSetting};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait AccountSettingsStore: Send {
    fn list_account_settings(&mut self) -> Result<Vec<StoredAccountSetting>, StoreError>;

    fn write_account_setting(
        &mut self,
        setting: &str,
        value_json: Option<&str>,
        mutation: &NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError>;
}
}
