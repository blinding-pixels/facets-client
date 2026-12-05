use facets_runtime_foundation::{
    AccountSealedRecordPublicationError, FilesRuntimeError, RuntimeStoreAccessError,
    FREE_ACCOUNT_DEVICES,
};

use super::{AccountRuntimeHost, RuntimeAccount};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeAccountBillingAllowance {
    pub devices_allowed: u64,
    pub storage_limit_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeAccountStorage {
    pub used_bytes: u64,
    pub limit_bytes: u64,
}

impl<H: AccountRuntimeHost + ?Sized> RuntimeAccount<'_, H> {
    pub fn account_billing_allowance(
        &self,
    ) -> Result<RuntimeAccountBillingAllowance, RuntimeStoreAccessError> {
        let stored = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .load_account_relay_billing_status()?;
        Ok(RuntimeAccountBillingAllowance {
            devices_allowed: stored.map_or(FREE_ACCOUNT_DEVICES, |stored| stored.devices_allowed),
            storage_limit_bytes: stored.map(|stored| stored.storage_limit_bytes),
        })
    }

    pub fn account_storage(
        &self,
    ) -> Result<Option<RuntimeAccountStorage>, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let Some(billing) = store.load_account_relay_billing_status()? else {
            return Ok(None);
        };
        Ok(Some(RuntimeAccountStorage {
            used_bytes: store.load_account_pool_storage_used()?.unwrap_or(0),
            limit_bytes: billing.storage_limit_bytes,
        }))
    }

    pub fn account_over_device_limit(&self) -> Result<bool, AccountSealedRecordPublicationError> {
        let allowance = self
            .account_billing_allowance()
            .map_err(AccountSealedRecordPublicationError::Store)?;
        let (_, devices) = self.account_device_list()?;
        Ok(devices.past_allowance(allowance.devices_allowed))
    }

    pub fn account_billing_refresh_due(&self) -> Result<bool, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .account_relay_billing_refresh_due()?)
    }

    pub fn reread_account_billing_observed_before(
        &self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .mark_account_relay_billing_refresh_due(observed_before_unix_ms)?)
    }

    pub fn save_account_billing_observation(
        &self,
        status: facets_sync::AccountBillingStatusResponse,
        observed_at_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let unsigned = |value: i64| {
            u64::try_from(value).map_err(|std::num::TryFromIntError { .. }| {
                RuntimeStoreAccessError::Store(facets_store::StoreError::InvalidLocalAccountState)
            })
        };
        let status = facets_store::StoredAccountRelayBillingStatus {
            devices_allowed: unsigned(status.devices_allowed)?,
            storage_limit_bytes: unsigned(status.storage_limit_bytes)?,
            observed_at_unix_ms,
        };
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .save_account_relay_billing_status(
                status,
                &FilesRuntimeError::QuotaDenied.persisted_reason(),
            )?)
    }
}
