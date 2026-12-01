#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeLockedBootstrapLifecycle {
    Uninitialized,
    Onboarding,
    RecoveryPending,
    TransferPending,
    Onboarded,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeDeviceRetirement {
    AccountDeleted,
    SignedOutOfAccount,
}

impl RuntimeDeviceRetirement {
    pub fn from_store_retirement(reason: facets_store::DeviceRetirementReason) -> Self {
        match reason {
            facets_store::DeviceRetirementReason::AccountDeleted => Self::AccountDeleted,
            facets_store::DeviceRetirementReason::SignedOutOfAccount => Self::SignedOutOfAccount,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeLockedBootstrapStatus {
    pub lifecycle: RuntimeLockedBootstrapLifecycle,
    pub onboarding_complete: bool,
    pub unlock_key_available: bool,
    pub recovery_available: bool,
    pub retirement: Option<RuntimeDeviceRetirement>,
}

impl RuntimeLockedBootstrapStatus {
    pub(crate) fn uninitialized() -> Self {
        Self {
            lifecycle: RuntimeLockedBootstrapLifecycle::Uninitialized,
            onboarding_complete: false,
            unlock_key_available: false,
            recovery_available: false,
            retirement: None,
        }
    }

    pub(crate) fn unavailable() -> Self {
        Self {
            lifecycle: RuntimeLockedBootstrapLifecycle::Unavailable,
            ..Self::uninitialized()
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RuntimeVaultUnlockRouting {
    pub(crate) account_subject: String,
    pub(crate) device_binding_id: String,
}

impl std::fmt::Debug for RuntimeVaultUnlockRouting {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeVaultUnlockRouting")
            .field("account_subject", &"<redacted>")
            .field("device_binding_id", &"<redacted>")
            .finish()
    }
}

pub(crate) use facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeRecoveryUnlockKeyRouting;
