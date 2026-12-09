use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::{
    AccountRecordContents, AccountRecordPublication, AccountRecordPublished,
    AccountSealedRecordPublicationError, ProfileContents, ProfileIdentity, ProfileName, Stamped,
};

use super::{AccountRuntimeHost, RuntimeAccount};
use crate::runtime_foundation::command_status::RuntimeCommandReport;

const PROFILE_NAME_MAX_CHARS: usize = 60;

pub(crate) fn valid_profile_name(first_name: &str, last_name: &str) -> Option<ProfileName> {
    let name = ProfileName {
        first_name: first_name.trim().to_string(),
        last_name: last_name.trim().to_string(),
    };
    (!name.first_name.is_empty()
        && [&name.first_name, &name.last_name].iter().all(|part| {
            part.chars().count() <= PROFILE_NAME_MAX_CHARS && !part.chars().any(char::is_control)
        }))
    .then_some(name)
}

impl<H: AccountRuntimeHost + ?Sized> RuntimeAccount<'_, H> {
    pub async fn publish_profile_async<T>(
        &self,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        self.publish_own_record(&ProfilePublication { account: self }, transport)
            .await
    }

    pub fn update_profile_name(&self, first_name: &str, last_name: &str) -> RuntimeCommandReport {
        let state = self.authority.state();
        let Some(name) = valid_profile_name(first_name, last_name) else {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::PROFILE_NAME_INVALID,
            );
        };
        let (Ok(_), Some(now)) = (
            self.authority.required_account_binding(),
            facets_clock_entropy::positive_unix_time_ms(),
        ) else {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING,
            );
        };
        let saved = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                ProfileContents::edit_held(&mut **store, |held| {
                    held.name = Some(Stamped::edit_after(held.name.as_ref(), now, name));
                })
            });
        match saved {
            Ok(()) => RuntimeCommandReport::applied(state),
            Err(error) => RuntimeCommandReport::unavailable(
                state,
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error),
            ),
        }
    }
}

struct ProfilePublication<'r, 'a, H: AccountRuntimeHost + ?Sized> {
    account: &'r RuntimeAccount<'a, H>,
}

impl<H: AccountRuntimeHost + ?Sized> AccountRecordPublication for ProfilePublication<'_, '_, H> {
    type Contents = ProfileContents;

    fn local_contents(
        &self,
        _: &ProfileContents,
    ) -> Result<ProfileContents, AccountSealedRecordPublicationError> {
        let binding = self.account.record_owner_binding()?;
        let assertion = match self
            .account
            .host
            .own_identity_assertion_bytes(&binding.account_id)
        {
            Ok(assertion) => Some(assertion),
            Err(facets_runtime_foundation::RuntimeIdentityAssertionPublicationError::Gated(
                facets_sync::Gate::AccountNotLinked,
            )) => None,
            Err(error) => {
                self.account.diagnostics.record_runtime_local_failure(
                    "profile-publication",
                    crate::RuntimeDiagnosticStage::PROFILE_PUBLICATION,
                    error.diagnostic_class(),
                    error.relay_unreachable(),
                );
                None
            }
        };
        let devices = facets_runtime_foundation::DeviceListContents::load_held(
            &mut **self
                .account
                .store
                .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
                .map_err(crate::RuntimeStoreAccessError::Store)?,
        )?;
        let wake_address = self
            .account
            .with_host_local_root(|root| {
                let (minted_at_unix_ms, secret) = devices.current_wake_secret(root);
                Stamped {
                    updated_at_unix_ms: minted_at_unix_ms,
                    value: secret.address(),
                }
            })
            .map_err(|unavailable| {
                facets_runtime_foundation::record_account_record_refusal(
                    self.account.diagnostics,
                    ProfileContents::KIND,
                    unavailable.reason.diagnostic_class(),
                );
                AccountSealedRecordPublicationError::LocalRootUnavailable
            })?;
        let mut store = self
            .account
            .store
            .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let mut held = ProfileContents::load_held(&mut **store)?;
        if held.name.is_none() {
            held.name = store
                .load_local_account_bootstrap_record(&binding.account_id)?
                .and_then(|record| {
                    Some(Stamped {
                        updated_at_unix_ms: 0,
                        value: ProfileName {
                            first_name: record.profile_first_name?,
                            last_name: record.profile_last_name.unwrap_or_default(),
                        },
                    })
                });
        }
        if held.picture.is_none() {
            held.picture = store
                .load_local_profile_avatar_asset(&binding.account_id)?
                .map(|avatar| Stamped {
                    updated_at_unix_ms: avatar.updated_at_unix_ms,
                    value: Some(STANDARD.encode(avatar.normalized_bytes)),
                });
        }
        let generation = store.load_account_authority_generation(&binding.account_id)?;
        let current = assertion.map(|assertion| ProfileIdentity {
            authority_generation: generation,
            assertion_base64: STANDARD.encode(assertion),
        });
        held.identity = held.identity.take().max(current);
        held.wake_address = Some(wake_address);
        held.save_held(&mut **store, false)?;
        Ok(held)
    }

    fn apply_merged(
        &self,
        merged: &ProfileContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let mut store = self
            .account
            .store
            .main_store_handle_lock_or_record_unavailable(self.account.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let held = ProfileContents::load_held(&mut **store)?;
        merged.union(&held).save_held(&mut **store, false)?;
        Ok(())
    }
}
