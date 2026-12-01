use facets_runtime_foundation::runtime_foundation::account_settings_registry::{
    load_account_settings, write_account_setting, AccountSetting, AccountSettingValue,
    AccountSettingWrite, AccountSettings,
};

use crate::{FacetsRuntime, RuntimeStoreAccessError};

impl FacetsRuntime {
    pub fn query_account_settings(&self) -> Result<AccountSettings, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?;
        load_account_settings(store.as_mut()).map_err(RuntimeStoreAccessError::from)
    }

    pub fn set_account_setting(
        &self,
        setting: AccountSetting,
        value: Option<&AccountSettingValue>,
        client_mutation_id: &str,
    ) -> Result<AccountSettingWrite, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?;
        write_account_setting(store.as_mut(), setting, value, client_mutation_id)
            .map_err(RuntimeStoreAccessError::from)
    }
}
