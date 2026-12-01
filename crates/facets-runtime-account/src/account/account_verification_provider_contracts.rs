use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;

pub use facets_runtime_foundation::runtime_foundation::account_contracts::{
    AccountProviderError, ManualVerificationUserPresenceChallenge,
    ManualVerificationUserPresenceReceipt,
};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeAccountVerificationState {
    Verified,
    #[default]
    Unavailable,
}

impl RuntimeAccountVerificationState {
    pub fn allows_remote_authority(self) -> bool {
        matches!(self, Self::Verified)
    }
}

pub trait AccountVerificationProvider: Send + Sync {
    fn account_verification_state(
        &self,
        _binding: &RuntimeAccountBinding,
    ) -> Result<RuntimeAccountVerificationState, AccountProviderError> {
        Ok(RuntimeAccountVerificationState::Unavailable)
    }

    fn confirm_manual_verification_user_presence(
        &self,
        _challenge: ManualVerificationUserPresenceChallenge,
    ) -> Result<ManualVerificationUserPresenceReceipt, AccountProviderError> {
        Err(AccountProviderError::new(
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE,
        ))
    }

    fn record_verified_remote_authority(
        &self,
        _binding: &RuntimeAccountBinding,
    ) -> Result<(), AccountProviderError> {
        Err(AccountProviderError::new(
            crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE,
        ))
    }

    fn clear_verified_remote_authority(&self) -> Result<(), AccountProviderError> {
        Ok(())
    }

    fn stage_manual_verification_user_presence(
        &self,
        _receipt: Option<ManualVerificationUserPresenceReceipt>,
    ) -> Result<(), AccountProviderError> {
        Err(AccountProviderError::new(
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE,
        ))
    }
}
