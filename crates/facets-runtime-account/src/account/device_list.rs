use facets_crypto::AccountSealedRecordKind;
use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::{
    AccountRecordContents, AccountRecordPublication, AccountRecordPublished,
    AccountSealedRecordPublicationError, DeviceListContents, DeviceListEntry,
    RuntimeAccountBinding, RuntimeDiagnosticErrorClass, DEVICE_NAME_MAX_CHARS,
};

use super::{AccountRuntimeHost, RuntimeAccount};

const DEVICE_LIST: AccountSealedRecordKind = AccountSealedRecordKind::DeviceList;

pub(crate) fn this_device_name() -> String {
    facets_runtime_foundation::platform::this_device_name()
        .chars()
        .take(DEVICE_NAME_MAX_CHARS)
        .collect()
}

impl<H: AccountRuntimeHost + ?Sized> RuntimeAccount<'_, H> {
    pub fn account_device_list(
        &self,
    ) -> Result<(RuntimeAccountBinding, DeviceListContents), AccountSealedRecordPublicationError>
    {
        let binding = self.record_owner_binding()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let list = self.held_device_list(&mut **store, &binding)?;
        Ok((binding, list))
    }

    pub(crate) fn record_owner_binding(
        &self,
    ) -> Result<RuntimeAccountBinding, crate::RuntimeStoreAccessError> {
        self.authority.required_account_binding().map_err(|error| {
            crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            }
        })
    }

    fn held_device_list(
        &self,
        store: &mut dyn facets_runtime_foundation::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
    ) -> Result<DeviceListContents, AccountSealedRecordPublicationError> {
        let held = DeviceListContents::load_held(store).map_err(|error| match error {
            facets_store::StoreError::InvalidLocalAccountState => self.device_list_unreadable(),
            error => error.into(),
        })?;
        let name = this_device_name();
        let entry = match held.entry(&binding.device_id) {
            Some(entry) if entry.name == name => return Ok(held),
            Some(entry) => DeviceListEntry {
                name,
                name_updated_at_unix_ms: entry.name_updated_at_unix_ms.saturating_add(1),
                ..entry.clone()
            },
            None => DeviceListEntry {
                device_id: binding.device_id.clone(),
                name,
                name_updated_at_unix_ms: 0,
                added_at_generation: store
                    .load_account_authority_generation(&binding.account_id)?,
                state: facets_runtime_foundation::AccountDeviceState::Active,
            },
        };
        Ok(held.with_entry(entry))
    }

    pub(crate) fn record_device_signed_out(
        &self,
        device_id: &str,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let binding = self.record_owner_binding()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let list = self
            .held_device_list(&mut **store, &binding)?
            .with_removed(device_id);
        Ok(store.save_device_signed_out(device_id, &list.encoded_text()?)?)
    }

    fn hand_over_if_moving(&self) -> Result<bool, AccountSealedRecordPublicationError> {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(true);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let devices = self.held_device_list(&mut **store, &binding)?;
        if !devices.device_is_handing_over(&binding.device_id) {
            return Ok(true);
        }
        for authority in store.list_space_authority_records()? {
            let Some(snapshot) = store.load_space_capability_snapshot(&authority.space_id)? else {
                continue;
            };
            let another_of_mine_holds_it = snapshot.devices.iter().any(|device| {
                device.device_binding_id != binding.device_id
                    && devices.device_is_active(&device.device_binding_id)
                    && !devices.device_is_handing_over(&device.device_binding_id)
                    && snapshot.device_holds_a_seat(&binding.account_id, &device.device_binding_id)
            });
            if snapshot.device_holds_a_seat(&binding.account_id, &binding.device_id)
                && !another_of_mine_holds_it
            {
                return Ok(false);
            }
        }
        let Some(now_unix_ms) = facets_sync::positive_unix_time_ms() else {
            return Ok(false);
        };
        if !store.complete_device_handover(&binding.account_id, now_unix_ms)? {
            return Ok(false);
        }
        devices
            .with_state(
                &binding.device_id,
                facets_runtime_foundation::AccountDeviceState::HandedOver,
            )
            .save_held(&mut **store, true)?;
        Ok(true)
    }

    async fn finish_owned_device_removals<T>(
        &self,
        transport: &mut T,
    ) -> Result<(), AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(());
        };
        let owned = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(crate::RuntimeStoreAccessError::Store)?;
            let devices = self.held_device_list(&mut **store, &binding)?;
            let mut owned = Vec::new();
            for device_id in self.host.devices_this_device_is_removing(&mut **store)? {
                if !devices.device_is_handing_over(&device_id) {
                    owned.push(device_id);
                }
            }
            owned
        };
        for device_id in owned {
            self.host
                .sign_out_removed_device(transport, &device_id)
                .await?;
            self.record_device_signed_out(&device_id)?;
        }
        Ok(())
    }

    pub async fn publish_device_list_async<T>(
        &self,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let handed_over = self.hand_over_if_moving()?;
        self.finish_owned_device_removals(transport).await?;
        let published = self
            .publish_own_record(&DeviceListPublication { account: self }, transport)
            .await?;
        self.finish_owned_device_removals(transport).await?;
        Ok(if handed_over {
            published
        } else {
            AccountRecordPublished::WaitingToHandOver
        })
    }

    pub(crate) async fn publish_own_record<P, T>(
        &self,
        publication: &P,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        P: AccountRecordPublication,
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        if self.authority.required_account_binding().is_err() {
            return Ok(AccountRecordPublished::Settled);
        }
        facets_runtime_foundation::publish_account_record(
            publication,
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }

    fn device_list_unreadable(&self) -> AccountSealedRecordPublicationError {
        facets_runtime_foundation::record_account_record_refusal(
            self.diagnostics,
            DEVICE_LIST,
            RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_CONTENTS_UNREADABLE,
        )
    }
}

struct DeviceListPublication<'r, 'a, H: AccountRuntimeHost + ?Sized> {
    account: &'r RuntimeAccount<'a, H>,
}

impl<H: AccountRuntimeHost + ?Sized> AccountRecordPublication for DeviceListPublication<'_, '_, H> {
    type Contents = DeviceListContents;

    fn local_contents(
        &self,
        _: &DeviceListContents,
    ) -> Result<DeviceListContents, AccountSealedRecordPublicationError> {
        self.account.account_device_list().map(|(_, list)| list)
    }

    fn apply_merged(
        &self,
        merged: &DeviceListContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let derived_address = self
            .account
            .with_host_local_root(|root| facets_crypto::PushWakeSecret::of_account(root).address())
            .map_err(|unavailable| {
                facets_runtime_foundation::record_account_record_refusal(
                    self.account.diagnostics,
                    DEVICE_LIST,
                    unavailable.reason.diagnostic_class(),
                );
                AccountSealedRecordPublicationError::LocalRootUnavailable
            })?;
        let mut store = self
            .account
            .store
            .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let held = DeviceListContents::load_held(&mut **store)?;
        let kept = merged.union(&held);
        let retired = kept
            .replaced_wake_addresses(&derived_address)
            .difference(&held.replaced_wake_addresses(&derived_address))
            .cloned()
            .collect::<Vec<_>>();
        store.save_merged_device_list(&kept.encoded_text()?, &retired)?;
        let active = |list: &DeviceListContents| {
            list.active_devices()
                .map(|entry| entry.device_id.clone())
                .collect::<Vec<_>>()
        };
        if active(&held) != active(merged) {
            self.account
                .host
                .owe_account_checks_in(&mut **store, &[facets_store::AccountCheck::InviteInbox])?;
        }
        Ok(())
    }
}

impl<H: AccountRuntimeHost + ?Sized> RuntimeAccount<'_, H> {
    pub async fn publish_trust_decisions_async<T>(
        &self,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(AccountRecordPublished::Settled);
        };
        facets_runtime_foundation::publish_account_record(
            &TrustDecisionsPublication {
                account: self,
                owner_account_subject: binding.account_id,
            },
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }
}

struct TrustDecisionsPublication<'r, 'a, H: AccountRuntimeHost + ?Sized> {
    account: &'r RuntimeAccount<'a, H>,
    owner_account_subject: String,
}

impl<H: AccountRuntimeHost + ?Sized> AccountRecordPublication
    for TrustDecisionsPublication<'_, '_, H>
{
    type Contents = facets_store::TrustDecisionsContents;

    fn local_contents(
        &self,
        _: &facets_store::TrustDecisionsContents,
    ) -> Result<facets_store::TrustDecisionsContents, AccountSealedRecordPublicationError> {
        Ok(self
            .account
            .store
            .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?
            .local_trust_decisions(&self.owner_account_subject)?)
    }

    fn apply_merged(
        &self,
        merged: &facets_store::TrustDecisionsContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        self.account
            .store
            .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?
            .apply_trust_decisions(&self.owner_account_subject, merged)
            .map_err(|error| match error {
                facets_store::TrustPinStoreError::Store(error) => error,
                _ => facets_store::StoreError::InvalidTrustPinState,
            })?;
        Ok(())
    }
}
