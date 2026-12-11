#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeAccountBinding {
    pub account_id: String,
    pub vault_id: String,
    pub device_id: String,
    pub account_public_key_base64: Option<String>,
    pub verified_email_claim_handles: Vec<String>,
}

impl std::fmt::Debug for RuntimeAccountBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeAccountBinding")
            .field("account_id", &"<redacted>")
            .field("vault_id", &"<redacted>")
            .field("device_id", &"<redacted>")
            .field(
                "account_public_key_base64",
                &self
                    .account_public_key_base64
                    .as_ref()
                    .map(|_| "<redacted>"),
            )
            .field(
                "verified_email_claim_handles",
                &format!("<redacted:{}>", self.verified_email_claim_handles.len()),
            )
            .finish()
    }
}

use facets_store::{LocalBootstrapState, StoredLocalAccountBootstrapRecord};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRecoveryPhraseSnapshot {
    pub revealed: bool,
    pub confirmed: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeAccountBootstrapSnapshot {
    pub facets_account_id: String,
    pub device_id: String,
    pub vault_id: String,
    pub bootstrap_state: LocalBootstrapState,
    pub vault_lineage_id: Option<String>,
    pub platform_unlock_key_id: Option<String>,
    pub platform_unlock_public_key: Option<String>,
    pub has_binding_statement: bool,
    pub binding_public_key_base64: Option<String>,
    pub profile_first_name: Option<String>,
    pub profile_last_name: Option<String>,
    pub profile_email: Option<String>,
    pub recovery_phrase: RuntimeRecoveryPhraseSnapshot,
    pub onboarding_completed: bool,
}

impl std::fmt::Debug for RuntimeAccountBootstrapSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeAccountBootstrapSnapshot")
            .field("facets_account_id", &self.facets_account_id)
            .field("device_id", &self.device_id)
            .field("vault_id", &self.vault_id)
            .field("bootstrap_state", &self.bootstrap_state)
            .field("vault_lineage_id", &self.vault_lineage_id)
            .field(
                "platform_unlock_key_id",
                &self.platform_unlock_key_id.as_ref().map(|_| "redacted"),
            )
            .field(
                "platform_unlock_public_key",
                &self.platform_unlock_public_key.as_ref().map(|_| "redacted"),
            )
            .field("has_binding_statement", &self.has_binding_statement)
            .field(
                "binding_public_key_base64",
                &self.binding_public_key_base64.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_first_name",
                &self.profile_first_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_last_name",
                &self.profile_last_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_email",
                &self.profile_email.as_ref().map(|_| "redacted"),
            )
            .field("recovery_phrase", &self.recovery_phrase)
            .field("onboarding_completed", &self.onboarding_completed)
            .finish()
    }
}

impl From<StoredLocalAccountBootstrapRecord> for RuntimeAccountBootstrapSnapshot {
    fn from(record: StoredLocalAccountBootstrapRecord) -> Self {
        Self {
            facets_account_id: record.facets_account_id,
            device_id: record.device_id,
            vault_id: record.vault_id,
            bootstrap_state: record.bootstrap_state,
            vault_lineage_id: record.vault_lineage_id,
            platform_unlock_key_id: record.platform_unlock_key_id,
            platform_unlock_public_key: record.platform_unlock_public_key,
            has_binding_statement: record.binding_public_key_base64.is_some()
                && record.binding_payload_base64.is_some()
                && record.binding_signature_base64.is_some(),
            binding_public_key_base64: record.binding_public_key_base64,
            profile_first_name: record.profile_first_name,
            profile_last_name: record.profile_last_name,
            profile_email: record.profile_email,
            recovery_phrase: RuntimeRecoveryPhraseSnapshot {
                revealed: record.recovery_phrase_revealed_at_unix_ms.is_some(),
                confirmed: record.recovery_phrase_confirmed_at_unix_ms.is_some(),
            },
            onboarding_completed: record.onboarding_completed_at_unix_ms.is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimePlatformUnlockPurpose {
    VaultUnlock,
    PresentationUnlock,
    RevealRecoveryPhrase,
    DeleteSpace,
    DeleteAccount,
    ConfirmVerification,
    AddDevice,
}

pub struct RuntimePlatformUnlockKeyCreateRequest {
    key_id: String,
    recovery_routing: Option<RuntimeRecoveryUnlockKeyRouting>,
    lock_fence: crate::runtime_authority::RuntimeLockFence,
    android_keystore_mode: bool,
}

impl RuntimePlatformUnlockKeyCreateRequest {
    pub fn for_new_key(
        key_id: String,
        recovery_routing: Option<RuntimeRecoveryUnlockKeyRouting>,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> Self {
        let android_keystore_mode = crate::platform::uses_android_keystore_unlock();
        if android_keystore_mode {
            facets_crypto::PlatformUnlockKeyCreation::stage_android_wrap_secret(&key_id);
        }
        Self {
            key_id,
            recovery_routing,
            lock_fence,
            android_keystore_mode,
        }
    }

    pub fn android_wrap_secret_base64(&self) -> Option<facets_crypto::Zeroizing<String>> {
        if self.android_keystore_mode {
            facets_crypto::PlatformUnlockKeyCreation::staged_android_wrap_secret_base64(
                &self.key_id,
            )
        } else {
            None
        }
    }

    pub fn creation_lock_fence(&self) -> crate::runtime_authority::RuntimeLockFence {
        self.lock_fence
    }

    pub fn created_key_id(&self) -> &str {
        &self.key_id
    }

    pub fn recovery_routing(&self) -> Option<&RuntimeRecoveryUnlockKeyRouting> {
        self.recovery_routing.as_ref()
    }

    pub fn into_recovery_routing(self) -> Option<RuntimeRecoveryUnlockKeyRouting> {
        self.recovery_routing
    }
}

impl std::fmt::Debug for RuntimePlatformUnlockKeyCreateRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimePlatformUnlockKeyCreateRequest")
            .field("key_id", &"<redacted>")
            .field("recovery_routing", &self.recovery_routing)
            .finish()
    }
}

pub struct RuntimePlatformUnlockUnwrapRequest {
    wrap_peer: facets_crypto::PlatformUnlockPeer,
    lock_fence: crate::runtime_authority::RuntimeLockFence,
}

impl RuntimePlatformUnlockUnwrapRequest {
    pub fn for_wrap_peer(
        wrap_peer: facets_crypto::PlatformUnlockPeer,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> Self {
        Self {
            wrap_peer,
            lock_fence,
        }
    }

    pub fn unwrap_lock_fence(&self) -> crate::runtime_authority::RuntimeLockFence {
        self.lock_fence
    }

    pub fn wrap_key_id(&self) -> &str {
        self.wrap_peer.key_id()
    }

    pub fn wrap_peer(&self) -> &facets_crypto::PlatformUnlockPeer {
        &self.wrap_peer
    }

    pub fn peer_public_key_base64(&self) -> String {
        self.wrap_peer.peer_public_key().to_base64()
    }
}

impl std::fmt::Debug for RuntimePlatformUnlockUnwrapRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimePlatformUnlockUnwrapRequest")
            .field("key_id", &"<redacted>")
            .finish()
    }
}

pub struct RuntimePlatformUnlockProofRequest {
    purpose: RuntimePlatformUnlockPurpose,
    challenge: facets_crypto::PlatformUnlockChallenge,
}

impl RuntimePlatformUnlockProofRequest {
    pub fn for_challenge(
        purpose: RuntimePlatformUnlockPurpose,
        challenge: facets_crypto::PlatformUnlockChallenge,
    ) -> Self {
        Self { purpose, challenge }
    }

    pub fn purpose(&self) -> RuntimePlatformUnlockPurpose {
        self.purpose
    }

    pub fn challenge_key_id(&self) -> &str {
        self.challenge.peer().key_id()
    }

    pub fn challenge(&self) -> &facets_crypto::PlatformUnlockChallenge {
        &self.challenge
    }

    pub fn challenge_base64(&self) -> String {
        self.challenge.challenge_base64()
    }

    pub fn into_challenge(self) -> facets_crypto::PlatformUnlockChallenge {
        self.challenge
    }
}

impl std::fmt::Debug for RuntimePlatformUnlockProofRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimePlatformUnlockProofRequest")
            .field("purpose", &self.purpose)
            .field("key_id", &"<redacted>")
            .finish()
    }
}

pub trait RuntimePlatformUnlockKeyPort: Send + Sync {
    fn create_platform_unlock_key(
        &self,
        request: &RuntimePlatformUnlockKeyCreateRequest,
    ) -> Result<facets_crypto::Zeroizing<Vec<u8>>, &'static str>;

    fn unwrap_with_platform_unlock_key(
        &self,
        request: &RuntimePlatformUnlockUnwrapRequest,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<facets_crypto::Zeroizing<Vec<u8>>, &'static str>;

    fn sign_platform_unlock_challenge(
        &self,
        request: &RuntimePlatformUnlockProofRequest,
    ) -> Result<facets_crypto::Zeroizing<Vec<u8>>, &'static str>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountProviderError {
    pub reason: crate::RuntimeDiagnosticErrorClass,
}

impl AccountProviderError {
    pub fn new(reason: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self { reason }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualVerificationUserPresenceChallenge {
    pub challenge_id: String,
    pub challenge_sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualVerificationUserPresenceReceipt {
    pub method_class: String,
    pub challenge_sha256_hex: String,
}

#[derive(PartialEq, Eq)]
pub struct RuntimeRecoveryUnlockKeyRouting {
    account_subject: String,
    prior_device_binding_id: String,
    registration_device_binding_id: String,
}

impl std::fmt::Debug for RuntimeRecoveryUnlockKeyRouting {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeRecoveryUnlockKeyRouting")
            .field("account_subject", &"<redacted>")
            .field("prior_device_binding_id", &"<redacted>")
            .field("registration_device_binding_id", &"<redacted>")
            .finish()
    }
}

impl RuntimeRecoveryUnlockKeyRouting {
    pub fn registration_device_binding_id(&self) -> &str {
        &self.registration_device_binding_id
    }
    pub fn account_subject(&self) -> &str {
        &self.account_subject
    }
    pub fn prior_device_binding_id(&self) -> &str {
        &self.prior_device_binding_id
    }
}

impl RuntimeRecoveryUnlockKeyRouting {
    pub fn from_account_recovery(
        account_subject: String,
        prior_device_binding_id: String,
        registration_device_binding_id: String,
    ) -> Self {
        Self {
            account_subject,
            prior_device_binding_id,
            registration_device_binding_id,
        }
    }
}

pub enum RecoveryBootstrapSource {
    Phrase {
        words: facets_crypto::RecoveryPhraseWords,
        device_name: String,
    },
    LinkedDevice {
        payload: facets_crypto::DeviceLinkPayload,
        device_name: String,
    },
}
