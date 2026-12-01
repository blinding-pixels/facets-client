#![deny(unreachable_pub)]

#[path = "runtime_account_component.rs"]
mod account;
#[cfg(any(test, feature = "test-support"))]
pub use account::MockAccountVerificationProvider;
use account::*;
pub use account::{
    bootstrap_record_from_snapshot, normalized_restore_phrase, set_unlock_key_binding_fields,
    sync_link_https_host_allowed, vault_root_wrap_from_metadata, AccountProviderError,
    AccountRuntimeHost, AccountVerificationProvider, DeviceLinkSessions,
    ManualVerificationUserPresenceChallenge, ManualVerificationUserPresenceReceipt,
    OnboardingSessionRegistry, RecoveryPhraseSessionRegistry, RuntimeAccount,
    RuntimeAccountBillingAllowance, RuntimeAccountBootstrapSnapshot, RuntimeAccountRecoveryFailure,
    RuntimeAccountRecoveryLinkSession, RuntimeAccountRecoveryNoticeReport,
    RuntimeAccountRecoveryNoticeStatus, RuntimeAccountRecoveryPrepareStatus,
    RuntimeAccountRecoveryWrapUploadReport, RuntimeAccountRecoveryWrapUploadStatus,
    RuntimeAccountVerificationProvider, RuntimeAccountVerificationState, RuntimeDeviceLinkCode,
    RuntimeDeviceLinkFailure, RuntimeDeviceRetirement, RuntimeLinkCountersignatureRequest,
    RuntimeLockedBootstrapLifecycle, RuntimePlatformUnlockKeyCreateRequest,
    RuntimePlatformUnlockKeyPort, RuntimePlatformUnlockProofRequest, RuntimePlatformUnlockPurpose,
    RuntimePlatformUnlockStaging, RuntimePlatformUnlockUnwrapRequest,
    RuntimeProfileRegistrationIntent, RuntimeRecoveryBootstrapInput,
    RuntimeRecoveryPhraseFreshProof, RuntimeRecoveryPhraseNativeDisplay,
    RuntimeSignedSyncLinkResponse, RuntimeSyncLinkCallback, RuntimeSyncLinkChallenge,
    SyncLinkCallbackProofSlot, UnavailableAccountVerificationProvider,
};
use facets_runtime_foundation::diagnostics::*;
use facets_runtime_foundation::runtime_foundation::security_contracts::SecurityUnlockOutcome;
use facets_runtime_foundation::{
    bootstrap, diagnostics, runtime_authority, runtime_capabilities, runtime_foundation,
    BackgroundDenial, HostVaultMaterial, LocalStoreHandle, RuntimeCloudSessionError,
    RuntimeSyncStartError, VaultBootstrapStoreHandle,
};
pub type AccountProviderHandle = std::sync::Arc<dyn AccountVerificationProvider>;
use facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionRefreshProof;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::{RuntimeStoreAccessError, SyncGateRefusal};
