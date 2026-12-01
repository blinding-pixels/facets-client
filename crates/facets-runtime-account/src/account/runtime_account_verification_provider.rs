use super::{
    AccountProviderError, AccountVerificationProvider, ManualVerificationUserPresenceChallenge,
    ManualVerificationUserPresenceReceipt, RuntimeAccountVerificationState,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::RuntimeAccountBootstrapSnapshot;
use std::sync::{Arc, Mutex, PoisonError};

const VERIFICATION_UNAVAILABLE: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE;
const USER_PRESENCE_UNAVAILABLE: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE;

#[derive(Clone, Default)]
pub struct RuntimeAccountVerificationProvider {
    state: Arc<RuntimeAccountVerificationProviderState>,
}

#[derive(Default)]
struct RuntimeAccountVerificationProviderState {
    staged_user_presence_receipt: Mutex<Option<ManualVerificationUserPresenceReceipt>>,
    verified_remote_authority: Mutex<Option<VerifiedRemoteAuthority>>,
}

struct VerifiedRemoteAuthority {
    account_id: String,
    vault_id: String,
    device_id: String,
    account_public_key_base64: String,
}

impl VerifiedRemoteAuthority {
    fn matches(&self, binding: &RuntimeAccountBinding) -> bool {
        self.account_id == binding.account_id
            && self.vault_id == binding.vault_id
            && self.device_id == binding.device_id
            && binding.account_public_key_base64.as_deref()
                == Some(self.account_public_key_base64.as_str())
    }
}

fn verification_unavailable<T>(_: PoisonError<T>) -> AccountProviderError {
    AccountProviderError::new(VERIFICATION_UNAVAILABLE)
}

fn user_presence_unavailable<T>(_: PoisonError<T>) -> AccountProviderError {
    AccountProviderError::new(USER_PRESENCE_UNAVAILABLE)
}

impl AccountVerificationProvider for RuntimeAccountVerificationProvider {
    fn account_verification_state(
        &self,
        binding: &RuntimeAccountBinding,
    ) -> Result<RuntimeAccountVerificationState, AccountProviderError> {
        let verified = self
            .state
            .verified_remote_authority
            .lock()
            .map_err(verification_unavailable)?;
        Ok(match verified.as_ref() {
            Some(verified) if verified.matches(binding) => {
                RuntimeAccountVerificationState::Verified
            }
            _ => RuntimeAccountVerificationState::Unavailable,
        })
    }

    fn confirm_manual_verification_user_presence(
        &self,
        challenge: ManualVerificationUserPresenceChallenge,
    ) -> Result<ManualVerificationUserPresenceReceipt, AccountProviderError> {
        let receipt = self
            .state
            .staged_user_presence_receipt
            .lock()
            .map_err(user_presence_unavailable)?
            .take()
            .ok_or(AccountProviderError::new(USER_PRESENCE_UNAVAILABLE))?;
        if receipt.challenge_sha256_hex != challenge.challenge_sha256_hex {
            return Err(AccountProviderError::new(USER_PRESENCE_UNAVAILABLE));
        }
        Ok(receipt)
    }

    fn record_verified_remote_authority(
        &self,
        binding: &RuntimeAccountBinding,
    ) -> Result<(), AccountProviderError> {
        let account_public_key_base64 =
            binding
                .account_public_key_base64
                .clone()
                .ok_or(AccountProviderError::new(
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                ))?;
        *self
            .state
            .verified_remote_authority
            .lock()
            .map_err(verification_unavailable)? = Some(VerifiedRemoteAuthority {
            account_id: binding.account_id.clone(),
            vault_id: binding.vault_id.clone(),
            device_id: binding.device_id.clone(),
            account_public_key_base64,
        });
        Ok(())
    }

    fn clear_verified_remote_authority(&self) -> Result<(), AccountProviderError> {
        *self
            .state
            .verified_remote_authority
            .lock()
            .map_err(verification_unavailable)? = None;
        Ok(())
    }

    fn stage_manual_verification_user_presence(
        &self,
        receipt: Option<ManualVerificationUserPresenceReceipt>,
    ) -> Result<(), AccountProviderError> {
        let staged = self.state.staged_user_presence_receipt.lock();
        let mut staged = match (staged, &receipt) {
            (Ok(staged), _) => staged,
            (Err(poisoned), None) => poisoned.into_inner(),
            (Err(poisoned), Some(_)) => return Err(user_presence_unavailable(poisoned)),
        };
        *staged = receipt;
        Ok(())
    }
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn mark_remote_authority_verified_from_bootstrap_record(
        &self,
    ) -> Result<(), RuntimeCommandReport> {
        let record = self.remote_authority_bootstrap_record()?;
        self.mark_remote_authority_verified_from_record(&record)
    }

    pub fn mark_remote_authority_verified_for_sync_link_challenge(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
    ) -> Result<(), RuntimeCommandReport> {
        let record = self.remote_authority_bootstrap_record()?;
        if record.facets_account_id != facets_account_id
            || record.device_id != device_id
            || record.binding_public_key_base64.as_deref() != Some(account_public_key)
            || !record.onboarding_completed
        {
            return Err(self.account_unavailable(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISMATCH,
            ));
        }
        let cleared: Result<_, crate::RuntimeStoreAccessError> =
            self.store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(Into::into)
                .and_then(|mut store| {
                    Ok(store
                        .clear_relay_deleted_account_deletion_request(&record.facets_account_id)?)
                });
        cleared.map_err(|error| self.account_store_unavailable(error))?;
        self.mark_remote_authority_verified_from_record(&record)
    }

    pub fn unlink_remote_authority_after_account_deletion(
        &self,
    ) -> Result<(), RuntimeCommandReport> {
        self.account_provider
            .clear_verified_remote_authority()
            .map_err(|error| self.account_unavailable(error.reason))
    }

    pub(crate) fn remote_authority_ended(
        &self,
        facets_account_id: &str,
    ) -> Result<bool, RuntimeCommandReport> {
        let ended: Result<bool, crate::RuntimeStoreAccessError> = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(Into::into)
            .and_then(|mut store| {
                let retirement = store.load_device_retirement()?;
                let request = store
                    .load_account_deletion_request(facets_account_id)
                    .inspect_err(|error| {
                        if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                            error
                        {
                            if *cause != facets_store::StoreFileMaterializationCause::Direct {
                                self.diagnostics.record_runtime_local_failure(
                                    "provider-cleanup",
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    {
                                        self.diagnostics.record_store_error_causes(
                                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                            error,
                                        );
                                        facets_runtime_foundation::runtime_sync_store_error_class(
                                            error,
                                        )
                                    },
                                    false,
                                );
                            }
                        }
                    })?;
                Ok(retirement.is_some()
                    || request.is_some_and(|request| request.state.relay_account_deleted()))
            });
        ended.map_err(|error| self.account_store_unavailable(error))
    }

    pub(crate) fn account_store_unavailable(
        &self,
        error: crate::RuntimeStoreAccessError,
    ) -> RuntimeCommandReport {
        self.account_unavailable(error.diagnostic_class())
    }

    fn remote_authority_bootstrap_record(
        &self,
    ) -> Result<RuntimeAccountBootstrapSnapshot, RuntimeCommandReport> {
        self.query_account_bootstrap()
            .map_err(|error| self.account_unavailable(error.diagnostic_class()))?
            .ok_or_else(|| {
                self.account_unavailable(
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                )
            })
    }

    fn mark_remote_authority_verified_from_record(
        &self,
        record: &RuntimeAccountBootstrapSnapshot,
    ) -> Result<(), RuntimeCommandReport> {
        if !record.onboarding_completed
            || !record.has_binding_statement
            || self.remote_authority_ended(&record.facets_account_id)?
        {
            return Err(self.account_unavailable(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
            ));
        }
        self.account_provider
            .record_verified_remote_authority(&RuntimeAccountBinding {
                account_id: record.facets_account_id.clone(),
                vault_id: record.vault_id.clone(),
                device_id: record.device_id.clone(),
                account_public_key_base64: record.binding_public_key_base64.clone(),
                verified_email_claim_handles: Vec::new(),
            })
            .map_err(|error| self.account_unavailable(error.reason))
    }
}
