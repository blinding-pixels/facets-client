use crate::RuntimeSyncConfig;

pub trait RuntimeSyncProgressCourierAccess {
    fn set_periodic_pull_deadline(&self, config: &RuntimeSyncConfig, deadline_unix_ms: u64);
}

pub trait RuntimeOwnDeviceSignOutAccess {
    fn devices_this_device_is_removing(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
    ) -> Result<Vec<String>, facets_store::StoreError>;
    fn owe_account_checks_in(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        checks: &[facets_store::AccountCheck],
    ) -> Result<(), facets_store::StoreError>;
    fn sign_out_removed_device<'a, T>(
        &self,
        transport: &'a mut T,
        device_id: &'a str,
    ) -> crate::MembershipReconciliationFuture<'a, ()>
    where
        T: crate::AsyncMembershipReconciliationTransport + ?Sized;
}
