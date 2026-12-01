#[path = "account/account_bootstrap.rs"]
mod bootstrap;
#[path = "account/recovery_phrase_sessions.rs"]
mod recovery_phrase_sessions;
pub(crate) use recovery_phrase_sessions::RecoveryPhraseDisplayReservation;
pub use recovery_phrase_sessions::RecoveryPhraseSessionRegistry;
#[path = "account/account_billing.rs"]
mod account_billing;
pub use account_billing::RuntimeAccountBillingAllowance;
#[path = "account/device_link.rs"]
mod device_link;
pub use device_link::{DeviceLinkSessions, RuntimeDeviceLinkCode, RuntimeDeviceLinkFailure};
#[path = "account/device_list.rs"]
mod device_list;
#[path = "account/account_sync_link_workflow.rs"]
mod link;
#[cfg(any(test, feature = "test-support"))]
#[path = "account/mock_provider.rs"]
mod mock_provider;
#[path = "account/onboarding_session.rs"]
mod onboarding_session;
#[path = "account/platform_unlock_requests.rs"]
mod platform_unlock_requests;
#[path = "account/platform_unlock_responses.rs"]
mod platform_unlock_responses;
#[path = "account/platform_unlock_staging.rs"]
mod platform_unlock_staging;
#[path = "account/profile.rs"]
mod profile;
#[path = "account/account_verification_provider_contracts.rs"]
mod provider;
#[path = "account/recovery_failure.rs"]
mod recovery_failure;
#[path = "account/recovery_notice.rs"]
mod recovery_notice;
#[path = "account/account_recovery_phrase_proof_session.rs"]
mod recovery_phrase_proof_session;
#[path = "account/recovery_relay_work.rs"]
mod recovery_relay_work;
#[path = "account/recovery_wrap_restore.rs"]
mod recovery_wrap_restore;
#[path = "account/recovery_wrap_upload.rs"]
mod recovery_wrap_upload;
#[path = "account/remote_authority_verification.rs"]
mod remote_authority_verification;
#[path = "account/account_locked_bootstrap_state.rs"]
mod runtime_state;
#[path = "account/account_bootstrap_contracts.rs"]
mod status;
#[path = "account/sync_link_callback_proof.rs"]
mod sync_link_callback_proof;
#[path = "account/unavailable_account_verification_provider.rs"]
mod unavailable_provider;
#[path = "account/runtime_account_verification_provider.rs"]
mod verification_provider;

pub use bootstrap::{
    bootstrap_record_from_snapshot, normalized_restore_phrase, set_unlock_key_binding_fields,
    vault_root_wrap_from_metadata,
};
pub use link::sync_link_https_host_allowed;
#[cfg(any(test, feature = "test-support"))]
pub use mock_provider::MockAccountVerificationProvider;
pub use onboarding_session::OnboardingSessionRegistry;
pub use platform_unlock_requests::{
    RuntimePlatformUnlockKeyCreateRequest, RuntimePlatformUnlockKeyPort,
    RuntimePlatformUnlockProofRequest, RuntimePlatformUnlockPurpose,
    RuntimePlatformUnlockUnwrapRequest,
};
pub use platform_unlock_staging::RuntimePlatformUnlockStaging;
pub use provider::{
    AccountProviderError, AccountVerificationProvider, ManualVerificationUserPresenceChallenge,
    ManualVerificationUserPresenceReceipt, RuntimeAccountVerificationState,
};
pub use recovery_failure::RuntimeAccountRecoveryFailure;
pub use recovery_notice::{RuntimeAccountRecoveryNoticeReport, RuntimeAccountRecoveryNoticeStatus};
pub use recovery_wrap_restore::{
    RuntimeAccountRecoveryLinkSession, RuntimeAccountRecoveryPrepareStatus,
};
pub use recovery_wrap_upload::{
    RuntimeAccountRecoveryWrapUploadReport, RuntimeAccountRecoveryWrapUploadStatus,
};
pub use runtime_state::{RuntimeDeviceRetirement, RuntimeLockedBootstrapLifecycle};
pub(crate) use runtime_state::{
    RuntimeLockedBootstrapStatus, RuntimeRecoveryUnlockKeyRouting, RuntimeVaultUnlockRouting,
};
pub use status::{
    RuntimeAccountBootstrapSnapshot, RuntimeLinkCountersignatureRequest,
    RuntimeProfileRegistrationIntent, RuntimeRecoveryBootstrapInput,
    RuntimeRecoveryPhraseFreshProof, RuntimeRecoveryPhraseNativeDisplay,
    RuntimeSignedSyncLinkResponse, RuntimeSyncLinkCallback, RuntimeSyncLinkChallenge,
};
pub(crate) use status::{
    RuntimeFreshProofChallenge, RuntimeFreshProofPurpose, RuntimeRecoveryPhraseChallengeSlot,
    RuntimeRecoveryPhraseDisplaySession,
};
pub use sync_link_callback_proof::SyncLinkCallbackProofSlot;
pub use unavailable_provider::UnavailableAccountVerificationProvider;
pub use verification_provider::RuntimeAccountVerificationProvider;

#[path = "account/account_runtime_host.rs"]
mod account_runtime_host;
pub use account_runtime_host::AccountRuntimeHost;

pub struct RuntimeAccount<'a, H: AccountRuntimeHost + ?Sized> {
    account_provider: &'a crate::AccountProviderHandle,
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host_vault_material: &'a std::sync::Mutex<Option<facets_crypto::LocalRootSecret>>,
    onboarding_sessions: &'a OnboardingSessionRegistry,
    platform_unlock_staging: &'a RuntimePlatformUnlockStaging,
    device_link_sessions: &'a DeviceLinkSessions,
    recovery_phrase_sessions: &'a crate::RecoveryPhraseSessionRegistry,
    store: &'a crate::LocalStoreHandle,
    sync_link_callback_proof: &'a SyncLinkCallbackProofSlot,
    vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
    host: &'a H,
}

impl<'a, H: AccountRuntimeHost + ?Sized> RuntimeAccount<'a, H> {
    pub fn new(
        account_provider: &'a crate::AccountProviderHandle,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host_vault_material: &'a std::sync::Mutex<Option<facets_crypto::LocalRootSecret>>,
        onboarding_sessions: &'a OnboardingSessionRegistry,
        platform_unlock_staging: &'a RuntimePlatformUnlockStaging,
        device_link_sessions: &'a DeviceLinkSessions,
        recovery_phrase_sessions: &'a crate::RecoveryPhraseSessionRegistry,
        store: &'a crate::LocalStoreHandle,
        sync_link_callback_proof: &'a SyncLinkCallbackProofSlot,
        vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
        host: &'a H,
    ) -> Self {
        Self {
            account_provider,
            authority,
            diagnostics,
            host_vault_material,
            onboarding_sessions,
            platform_unlock_staging,
            device_link_sessions,
            recovery_phrase_sessions,
            store,
            sync_link_callback_proof,
            vault_bootstrap_store,
            host,
        }
    }
}
