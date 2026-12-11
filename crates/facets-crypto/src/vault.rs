pub(crate) mod account_sealed_record;
pub(crate) mod android_platform_unlock_key;
pub(crate) mod background_open_key;
pub(crate) mod backup_envelope;
pub(crate) mod device_link;
pub(crate) mod identifiers;
pub(crate) mod platform_unlock_key;
pub(crate) mod provider_types;
pub(crate) mod providers;
pub(crate) mod push_wake;
pub(crate) mod recovery;
pub(crate) mod recovery_phrase;
pub(crate) mod secrets;
pub(crate) mod wrap_cipher;

#[cfg(test)]
mod android_platform_unlock_key_properties;
#[cfg(test)]
mod background_open_key_properties;
#[cfg(test)]
mod platform_unlock_key_properties;

pub use android_platform_unlock_key::AndroidUnlockWrapEnvelope;
pub use background_open_key::{
    unwrap_local_root_with_background_open_key, wrap_local_root_for_background_open_key,
    BackgroundOpenKey, BackgroundOpenVaultProvider,
};

pub use identifiers::{compute_vault_lineage_id, generate_prefixed_id, generate_vault_id};
#[cfg(any(test, feature = "test-support"))]
pub(crate) use platform_unlock_key::SoftwarePlatformUnlockKey;
pub use platform_unlock_key::{
    platform_unlock_challenge_answer_from_response, platform_unlock_key_creation_from_response,
    platform_unlock_unwrap_from_response, wrap_local_root_for_platform_unlock_key,
    PlatformUnlockChallenge, PlatformUnlockDerivation, PlatformUnlockKeyCreation,
    PlatformUnlockMaterialSource, PlatformUnlockPeer, PlatformUnlockProviderConfig,
    PlatformUnlockPublicKey, PlatformUnlockSecret, PlatformUnlockVaultProvider,
    PLATFORM_UNLOCK_PUBLIC_KEY_LEN,
};
pub(crate) use provider_types::{ProvisionedVaultWrap, UnwrappedVaultRoot};
pub use provider_types::{
    VaultDenialCategory, VaultPortabilityClass, VaultProviderContext, VaultProviderDiagnosticClass,
    VaultProviderFailure, VaultProviderKind, VaultWrapMetadata, VaultWrapProvider,
    VaultWrapRequest,
};
#[cfg(feature = "test-support")]
pub use providers::TestVaultProvider;
pub use providers::UnavailableVaultProvider;
pub use recovery::{
    unwrap_local_root_with_recovery_phrase, unwrap_local_root_with_recovery_phrase_words,
    validate_portable_recovery_wrap_metadata, wrap_local_root_with_recovery_phrase,
    wrap_local_root_with_recovery_phrase_words, RecoveryPhraseVaultProvider,
};
pub(crate) use secrets::LocalRootDerivation;
pub use secrets::{LocalRootSecret, WrappedLocalRoot};
pub use wrap_cipher::{
    compute_recovery_root_binding_mac, verify_recovery_root_binding_mac,
    RECOVERY_ROOT_BINDING_MAC_LEN,
};
