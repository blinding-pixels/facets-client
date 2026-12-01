use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{RuntimeAccountVerificationState, RuntimeSyncStartError};

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn ensure_verified_account_for_remote_authority(
        &self,
    ) -> Result<(), RuntimeSyncStartError> {
        let state = self.account_verification_state_for_remote_authority()?;
        if state.allows_remote_authority() {
            Ok(())
        } else {
            Err(account_verification_denial_to_sync_start_error(state))
        }
    }

    pub(crate) fn account_verification_state_for_remote_authority(
        &self,
    ) -> Result<RuntimeAccountVerificationState, RuntimeSyncStartError> {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| RuntimeSyncStartError::AccountBindingRequired)?
            .clone()
            .ok_or(RuntimeSyncStartError::AccountBindingRequired)?;
        self.account_provider
            .account_verification_state(&binding)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_REMOTE_ACCOUNT_VERIFICATION,
                    error.reason,
                    false,
                );
                RuntimeSyncStartError::AccountVerificationUnavailable
            })
    }

    pub fn account_remote_authority_linked(&self) -> Result<bool, RuntimeCommandReport> {
        let binding = match self.authority.lock_account_binding() {
            Ok(binding) => binding.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        };
        if let Some(binding) = binding {
            if self.remote_authority_ended(&binding.account_id)? {
                return Ok(false);
            }
        }
        match self.account_verification_state_for_remote_authority() {
            Ok(RuntimeAccountVerificationState::Verified) => Ok(true),
            Ok(state) => Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                account_verification_denial_to_sync_start_error(state).diagnostic_class(),
            )),
            Err(RuntimeSyncStartError::AccountBindingRequired) => Ok(false),
            Err(error) => Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                error.diagnostic_class(),
            )),
        }
    }
}

pub(crate) fn account_verification_denial_to_sync_start_error(
    state: RuntimeAccountVerificationState,
) -> RuntimeSyncStartError {
    match state {
        RuntimeAccountVerificationState::Verified => RuntimeSyncStartError::AccountSessionInvalid,
        RuntimeAccountVerificationState::Unavailable => {
            RuntimeSyncStartError::AccountVerificationUnavailable
        }
    }
}
