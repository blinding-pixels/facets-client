pub use facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeAccountBootstrapSnapshot;

pub struct RuntimeRecoveryBootstrapInput {
    pub(crate) source: facets_runtime_foundation::RecoveryBootstrapSource,
    pub(crate) created_key: facets_crypto::PlatformUnlockKeyCreation,
    pub(crate) unlock_key_routing: Option<super::RuntimeRecoveryUnlockKeyRouting>,
    pub(crate) lock_fence: crate::runtime_authority::RuntimeLockFence,
}

impl RuntimeRecoveryBootstrapInput {
    pub fn recovery_lock_fence(&self) -> crate::runtime_authority::RuntimeLockFence {
        self.lock_fence
    }

    pub fn into_recovery_parts(
        self,
    ) -> (
        facets_runtime_foundation::RecoveryBootstrapSource,
        facets_crypto::PlatformUnlockKeyCreation,
        Option<super::RuntimeRecoveryUnlockKeyRouting>,
    ) {
        (self.source, self.created_key, self.unlock_key_routing)
    }
    pub(crate) fn for_unlock_key(
        source: facets_runtime_foundation::RecoveryBootstrapSource,
        created_key: facets_crypto::PlatformUnlockKeyCreation,
        request: super::RuntimePlatformUnlockKeyCreateRequest,
    ) -> Result<Self, crate::RuntimeDiagnosticErrorClass> {
        let lock_fence = request.creation_lock_fence();
        let unlock_key_routing = request
            .into_recovery_routing()
            .ok_or(crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID)?;
        Ok(Self {
            source,
            created_key,
            unlock_key_routing: Some(unlock_key_routing),
            lock_fence,
        })
    }
}

pub(crate) fn recovery_phrase_source<W>(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    words: &[(usize, W)],
) -> Result<facets_runtime_foundation::RecoveryBootstrapSource, crate::RuntimeDiagnosticErrorClass>
where
    W: AsRef<str>,
{
    let phrase_words = super::normalized_restore_phrase(words).map_err(|failure| {
        diagnostics.record_runtime_local_failure(
            "recovery-phrase-bootstrap-input",
            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
            crate::diagnostics::runtime_vault_provider_diagnostic_class(failure.diagnostic_class()),
            false,
        );
        crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_INCOMPLETE
    })?;
    Ok(facets_runtime_foundation::RecoveryBootstrapSource::Phrase {
        words: phrase_words,
        device_name: super::device_list::this_device_name(),
    })
}

#[derive(PartialEq, Eq)]
pub struct RuntimeRecoveryPhraseNativeDisplay {
    pub words: facets_crypto::RecoveryPhraseWords,
    pub revealed_at_unix_ms: u64,
    pub display_session_id: u64,
    pub challenge_slots: Vec<RuntimeRecoveryPhraseChallengeSlot>,
    pub replaces_earlier_phrase: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRecoveryPhraseChallengeSlot {
    pub position: usize,
    pub expected_word_length: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeRecoveryPhraseDisplaySession {
    pub(crate) display_session_id: u64,
    pub(crate) challenge_slots: Vec<RuntimeRecoveryPhraseChallengeSlot>,
    pub(crate) revealed_at_unix_ms: u64,
    pub(crate) fresh_proof_source: &'static str,
}

#[derive(PartialEq, Eq)]
pub struct RuntimeProfileRegistrationIntent {
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub profile_picture_ref: Option<String>,
}

impl RuntimeProfileRegistrationIntent {
    pub(crate) fn has_valid_name(&self) -> bool {
        super::profile::valid_profile_name(&self.first_name, &self.last_name).is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeLinkCountersignatureRequest {
    pub schema_version: u16,
    pub facets_account_id: String,
    pub clerk_subject_id: String,
    pub authority_generation: u64,
    pub issued_at_unix_ms: u64,
    pub assertion_digest_sha256_base64url: String,
    pub account_binding_public_key_sha256_base64url: String,
    pub invite_inbox_public_key_sha256_base64url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSyncLinkCallback {
    DesktopScheme,
    UniversalLink,
}

impl RuntimeSyncLinkCallback {
    pub const ALL: [Self; 2] = [Self::DesktopScheme, Self::UniversalLink];

    pub fn uri(self) -> &'static str {
        match self {
            Self::DesktopScheme => {
                facets_sync::relay::transport::link::DESKTOP_SYNC_LINK_CALLBACK_URI
            }
            Self::UniversalLink => {
                facets_sync::relay::transport::link::UNIVERSAL_SYNC_LINK_CALLBACK_URI
            }
        }
    }

    pub fn of(url: &reqwest::Url) -> Option<Self> {
        if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
            return None;
        }
        let base = format!("{}://{}{}", url.scheme(), url.host_str()?, url.path());
        Self::ALL
            .into_iter()
            .find(|callback| callback.uri() == base)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncLinkChallenge {
    pub link_challenge_id: String,
    pub facets_account_id: String,
    pub device_id: String,
    pub account_public_key: String,
    pub account_public_key_commitment: String,
    pub device_public_key_commitment: String,
    pub challenge_nonce: String,
    pub callback_uri: String,
    pub short_code: String,
    pub website_url: String,
    pub expires_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSignedSyncLinkResponse {
    pub response_version: u64,
    pub link_challenge_id: String,
    pub signed_payload: String,
    pub signature: String,
    pub signed_at_unix_ms: u64,
}

impl std::fmt::Debug for RuntimeProfileRegistrationIntent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeProfileRegistrationIntent")
            .field("first_name", &"redacted")
            .field("last_name", &"redacted")
            .field("email", &"redacted")
            .field("profile_picture_ref", &"redacted")
            .finish()
    }
}

pub use facets_runtime_foundation::runtime_foundation::fresh_proof_contracts::RuntimeRecoveryPhraseFreshProof;
pub(crate) use facets_runtime_foundation::runtime_foundation::fresh_proof_contracts::{
    RuntimeFreshProofChallenge, RuntimeFreshProofPurpose,
};
