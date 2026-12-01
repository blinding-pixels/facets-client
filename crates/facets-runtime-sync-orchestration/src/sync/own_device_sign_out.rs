pub fn devices_this_device_is_removing(
    store: &mut dyn crate::LocalRuntimeStore,
) -> Result<Vec<String>, facets_store::StoreError> {
    store.list_sync_step_retry_keys(facets_store::SyncStepKind::DeviceSignOut)
}

pub fn owe_account_checks_in(
    store: &mut dyn crate::LocalRuntimeStore,
    checks: &[facets_store::AccountCheck],
) -> Result<(), facets_store::StoreError> {
    store.mark_account_checks_owed(checks)
}

pub fn sign_out_removed_device<'a, T>(
    transport: &'a mut T,
    device_id: &'a str,
) -> crate::MembershipReconciliationFuture<'a, ()>
where
    T: crate::AsyncMembershipReconciliationTransport + ?Sized,
{
    transport.sign_out_account_device_async(device_id)
}
