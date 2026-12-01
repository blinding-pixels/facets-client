use crate::{query_account_status, AccountBootstrapStatusDto};
use facets_runtime::{FacetsRuntime, RuntimeLockedBootstrapLifecycle};
use serde::Serialize;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "scope",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountStatusDto {
    LockedBootstrap {
        local_bootstrap_state: LockedBootstrapStateDto,
        onboarding_complete: bool,
        unlock_key_available: bool,
        recovery_available: bool,
        retirement_reason: Option<DeviceRetirementReasonDto>,
    },
    Full(#[cfg_attr(feature = "specta-types", specta(inline))] AccountBootstrapStatusDto),
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum LockedBootstrapStateDto {
    Uninitialized,
    Onboarding,
    RecoveryPending,
    TransferPending,
    Onboarded,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DeviceRetirementReasonDto {
    AccountDeleted,
    SignedOutOfAccount,
}

impl From<facets_runtime::RuntimeDeviceRetirement> for DeviceRetirementReasonDto {
    fn from(retirement: facets_runtime::RuntimeDeviceRetirement) -> Self {
        match retirement {
            facets_runtime::RuntimeDeviceRetirement::AccountDeleted => Self::AccountDeleted,
            facets_runtime::RuntimeDeviceRetirement::SignedOutOfAccount => Self::SignedOutOfAccount,
        }
    }
}

pub fn query_account_status_for_runtime(runtime: &FacetsRuntime) -> AccountStatusDto {
    if !runtime.main_store_is_open() || runtime.authority().presentation_locked() {
        let status = runtime.account().query_locked_bootstrap_status();
        return AccountStatusDto::LockedBootstrap {
            local_bootstrap_state: match status.lifecycle {
                RuntimeLockedBootstrapLifecycle::Uninitialized => {
                    LockedBootstrapStateDto::Uninitialized
                }
                RuntimeLockedBootstrapLifecycle::Onboarding => LockedBootstrapStateDto::Onboarding,
                RuntimeLockedBootstrapLifecycle::RecoveryPending => {
                    LockedBootstrapStateDto::RecoveryPending
                }
                RuntimeLockedBootstrapLifecycle::TransferPending => {
                    LockedBootstrapStateDto::TransferPending
                }
                RuntimeLockedBootstrapLifecycle::Onboarded => LockedBootstrapStateDto::Onboarded,
                RuntimeLockedBootstrapLifecycle::Unavailable => {
                    LockedBootstrapStateDto::Unavailable
                }
            },
            onboarding_complete: status.onboarding_complete,
            unlock_key_available: status.unlock_key_available,
            recovery_available: status.recovery_available,
            retirement_reason: status.retirement.map(DeviceRetirementReasonDto::from),
        };
    }
    AccountStatusDto::Full(query_account_status(runtime))
}
