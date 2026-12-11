use crate::digest::{hkdf_sha256_32, Sha256Hmac};
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use hmac::Mac;
use serde::Deserialize;
use zeroize::{Zeroize, Zeroizing};

use super::{
    LocalRootDerivation, LocalRootSecret, VaultDenialCategory, VaultPortabilityClass,
    VaultProviderContext, VaultProviderFailure, VaultProviderKind, VaultWrapMetadata,
    WrappedLocalRoot,
};

const WRAP_FORMAT_VERSION: u8 = 2;
const BIP39_RECOVERY_WRAP_KEY_SOURCE_SUITE: u8 = 0x02;
const PLATFORM_ECDH_P256_WRAP_KEY_SOURCE_SUITE: u8 = 0x03;
const DEVICE_RANDOM_KEY_WRAP_KEY_SOURCE_SUITE: u8 = 0x04;
const WRAP_NONCE_LEN: usize = 12;
pub(super) const LOCAL_ROOT_LEN: usize = 32;
const AES_256_GCM_TAG_LEN: usize = 16;
const WRAPPED_ROOT_LEN: usize = 2 + WRAP_NONCE_LEN + LOCAL_ROOT_LEN + AES_256_GCM_TAG_LEN;
pub(super) const RECOVERY_ROOT_BINDING_DOMAIN: &[u8] = b"facets-recovery-wrap-binding-v1";
pub const RECOVERY_ROOT_BINDING_MAC_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrapKeySourceSuite {
    Bip39Recovery,
    PlatformEcdhP256,
    DeviceRandomKey,
}

impl WrapKeySourceSuite {
    fn for_context(context: &VaultProviderContext) -> Self {
        match context.provider_kind {
            VaultProviderKind::Recovery => Self::Bip39Recovery,
            VaultProviderKind::LocalDevice => Self::PlatformEcdhP256,
            VaultProviderKind::BackgroundKey => Self::DeviceRandomKey,
        }
    }

    fn from_byte(value: u8) -> Result<Self, VaultProviderFailure> {
        match value {
            BIP39_RECOVERY_WRAP_KEY_SOURCE_SUITE => Ok(Self::Bip39Recovery),
            PLATFORM_ECDH_P256_WRAP_KEY_SOURCE_SUITE => Ok(Self::PlatformEcdhP256),
            DEVICE_RANDOM_KEY_WRAP_KEY_SOURCE_SUITE => Ok(Self::DeviceRandomKey),
            _ => Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::WrappedRootSuiteUnknown,
            )),
        }
    }

    fn as_byte(self) -> u8 {
        match self {
            Self::Bip39Recovery => BIP39_RECOVERY_WRAP_KEY_SOURCE_SUITE,
            Self::PlatformEcdhP256 => PLATFORM_ECDH_P256_WRAP_KEY_SOURCE_SUITE,
            Self::DeviceRandomKey => DEVICE_RANDOM_KEY_WRAP_KEY_SOURCE_SUITE,
        }
    }
}

pub(super) fn wrap_local_root(
    context: &VaultProviderContext,
    provider_seed: &[u8],
    local_root: &LocalRootSecret,
    metadata: &VaultWrapMetadata,
) -> Result<WrappedLocalRoot, VaultProviderFailure> {
    if local_root.expose_bytes().len() != LOCAL_ROOT_LEN {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::LocalRootShapeInvalid,
        ));
    }
    let suite = WrapKeySourceSuite::for_context(context);
    let wrap_key = derive_wrap_key(context, provider_seed, metadata, suite)?;
    let cipher = Aes256Gcm::new_from_slice(wrap_key.as_ref()).map_err(
        |aes_gcm::aes::cipher::InvalidLength| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::WrapEncryptKeyUnavailable,
            )
        },
    )?;

    let aad = wrap_additional_data(metadata, suite)?;
    let mut nonce_bytes = [0_u8; WRAP_NONCE_LEN];
    facets_clock_entropy::fill_bytes(&mut nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: local_root.expose_bytes(),
                aad: &aad,
            },
        )
        .map_err(|aes_gcm::Error| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::WrapEncryptionFailed,
            )
        })?;

    let mut wrapped_bytes = Vec::with_capacity(WRAPPED_ROOT_LEN);
    wrapped_bytes.push(WRAP_FORMAT_VERSION);
    wrapped_bytes.push(suite.as_byte());
    wrapped_bytes.extend_from_slice(&nonce_bytes);
    wrapped_bytes.extend_from_slice(&ciphertext);
    WrappedLocalRoot::from_bytes(wrapped_bytes)
}

pub(super) fn unwrap_local_root(
    context: &VaultProviderContext,
    provider_seed: &[u8],
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<LocalRootSecret, VaultProviderFailure> {
    let wrapped_bytes = wrapped_root.expose_bytes();
    let suite = parse_wrapped_root(wrapped_bytes)?;

    let wrap_key = derive_wrap_key(context, provider_seed, metadata, suite)?;
    let cipher = Aes256Gcm::new_from_slice(wrap_key.as_ref()).map_err(
        |aes_gcm::aes::cipher::InvalidLength| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::WrapDecryptKeyUnavailable,
            )
        },
    )?;

    let aad = wrap_additional_data(metadata, suite)?;
    let nonce_start = 2;
    let ciphertext_start = nonce_start + WRAP_NONCE_LEN;
    let nonce = Nonce::from_slice(&wrapped_bytes[nonce_start..ciphertext_start]);
    let ciphertext = &wrapped_bytes[ciphertext_start..];
    let mut local_root_bytes = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|aes_gcm::Error| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::WrapDecryptionFailed,
            )
        })?;
    if suite != WrapKeySourceSuite::for_context(context) {
        local_root_bytes.zeroize();
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::WrappedRootSuiteMismatch,
        ));
    }
    LocalRootSecret::from_bytes(local_root_bytes)
}

fn parse_wrapped_root(wrapped_bytes: &[u8]) -> Result<WrapKeySourceSuite, VaultProviderFailure> {
    if wrapped_bytes.len() < 2 {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::WrappedRootHeaderTruncated,
        ));
    }
    if wrapped_bytes[0] != WRAP_FORMAT_VERSION {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::WrappedRootFormatUnsupported,
        ));
    }
    let suite = WrapKeySourceSuite::from_byte(wrapped_bytes[1])?;
    if wrapped_bytes.len() != WRAPPED_ROOT_LEN {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::WrappedRootLengthInvalid,
        ));
    }
    Ok(suite)
}

fn derive_wrap_key(
    context: &VaultProviderContext,
    provider_seed: &[u8],
    metadata: &VaultWrapMetadata,
    suite: WrapKeySourceSuite,
) -> Result<Zeroizing<[u8; 32]>, VaultProviderFailure> {
    let platform_key_source = match suite {
        WrapKeySourceSuite::Bip39Recovery | WrapKeySourceSuite::DeviceRandomKey => None,
        WrapKeySourceSuite::PlatformEcdhP256 => Some(platform_key_source(metadata)?),
    };
    let mut info = Vec::with_capacity(
        context.account_subject.len()
            + context.provider_kind.as_str().len()
            + context.portability_class.as_str().len()
            + context.device_binding_id.len()
            + 64,
    );
    info.extend_from_slice(b"facets-vault-wrap-key-v1");
    info.extend_from_slice(context.account_subject.as_bytes());
    info.push(0);
    info.extend_from_slice(context.provider_kind.as_str().as_bytes());
    info.push(0);
    info.extend_from_slice(context.portability_class.as_str().as_bytes());
    if context.portability_class == VaultPortabilityClass::DeviceBound {
        info.push(0);
        info.extend_from_slice(context.device_binding_id.as_bytes());
    }
    if let Some((key_id, ephemeral_public_key)) = platform_key_source {
        info.push(0);
        info.extend_from_slice(key_id.as_bytes());
        info.push(0);
        info.extend_from_slice(&ephemeral_public_key);
    }
    Ok(hkdf_sha256_32(None, provider_seed, &info))
}

fn platform_key_source(
    metadata: &VaultWrapMetadata,
) -> Result<(String, Vec<u8>), VaultProviderFailure> {
    let view = parse_public_metadata(metadata)?;
    let Some(key_id) = view.platform_unlock_key_id else {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::WrapPlatformKeyIdMissing,
        ));
    };
    if let Some(ephemeral) = view.ephemeral_public_key_base64.as_deref() {
        let ephemeral_public_key =
            super::PlatformUnlockPublicKey::from_wrap_metadata_base64(ephemeral)?
                .sec1_bytes()
                .to_vec();
        return Ok((key_id, ephemeral_public_key));
    }
    if let (Some(signing_key), Some(iv), Some(ciphertext)) = (
        view.android_signing_public_key_base64.as_deref(),
        view.android_wrapped_key_iv_base64.as_deref(),
        view.android_wrapped_key_ciphertext_base64.as_deref(),
    ) {
        let mut binding = super::PlatformUnlockPublicKey::from_wrap_metadata_base64(signing_key)?
            .sec1_bytes()
            .to_vec();
        binding.push(0);
        binding.extend_from_slice(iv.as_bytes());
        binding.push(0);
        binding.extend_from_slice(ciphertext.as_bytes());
        return Ok((key_id, binding));
    }
    Err(VaultProviderFailure::new(
        VaultDenialCategory::ProviderUnavailable,
        crate::VaultProviderDiagnosticClass::WrapPlatformEphemeralKeyMissing,
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicMetadataView {
    vault_id: String,
    account_subject: String,
    device_binding_id: String,
    lineage_id: String,
    #[serde(default)]
    platform_unlock_key_id: Option<String>,
    #[serde(default)]
    ephemeral_public_key_base64: Option<String>,
    #[serde(default)]
    platform_unlock_mode: Option<String>,
    #[serde(default)]
    android_wrapped_key_iv_base64: Option<String>,
    #[serde(default)]
    android_wrapped_key_ciphertext_base64: Option<String>,
    #[serde(default)]
    android_signing_public_key_base64: Option<String>,
}

fn parse_public_metadata(
    metadata: &VaultWrapMetadata,
) -> Result<PublicMetadataView, VaultProviderFailure> {
    serde_json::from_str::<PublicMetadataView>(&metadata.public_metadata_json).map_err(|error| {
        let diagnostic = match error.classify() {
            serde_json::error::Category::Io => {
                crate::VaultProviderDiagnosticClass::WrapMetadataJsonIo
            }
            serde_json::error::Category::Syntax => {
                crate::VaultProviderDiagnosticClass::WrapMetadataJsonSyntax
            }
            serde_json::error::Category::Data => {
                crate::VaultProviderDiagnosticClass::WrapMetadataJsonData
            }
            serde_json::error::Category::Eof => {
                crate::VaultProviderDiagnosticClass::WrapMetadataJsonEof
            }
        };
        VaultProviderFailure::new(VaultDenialCategory::ProviderUnavailable, diagnostic)
    })
}

pub(super) fn canonical_wrap_context(
    metadata: &VaultWrapMetadata,
) -> Result<Vec<u8>, VaultProviderFailure> {
    let public_metadata = parse_public_metadata(metadata)?;
    let mut aad = Vec::with_capacity(
        metadata.vault_id.len()
            + metadata.wrap_id.len()
            + public_metadata.vault_id.len()
            + public_metadata.account_subject.len()
            + public_metadata.device_binding_id.len()
            + public_metadata.lineage_id.len()
            + public_metadata
                .platform_unlock_key_id
                .as_ref()
                .map_or(0, String::len)
            + public_metadata
                .ephemeral_public_key_base64
                .as_ref()
                .map_or(0, String::len)
            + 96,
    );
    aad.extend_from_slice(b"facets-vault-wrap-aad-v1");
    aad.extend_from_slice(metadata.vault_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(metadata.wrap_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(metadata.provider_kind.as_str().as_bytes());
    aad.push(0);
    aad.extend_from_slice(metadata.portability_class.as_str().as_bytes());
    aad.push(0);
    aad.extend_from_slice(&metadata.root_generation.to_be_bytes());
    aad.push(0);
    aad.extend_from_slice(public_metadata.vault_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(public_metadata.account_subject.as_bytes());
    aad.push(0);
    aad.extend_from_slice(public_metadata.device_binding_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(public_metadata.lineage_id.as_bytes());
    for platform_field in [
        public_metadata.platform_unlock_key_id.as_deref(),
        public_metadata.ephemeral_public_key_base64.as_deref(),
        public_metadata.platform_unlock_mode.as_deref(),
        public_metadata.android_wrapped_key_iv_base64.as_deref(),
        public_metadata
            .android_wrapped_key_ciphertext_base64
            .as_deref(),
        public_metadata.android_signing_public_key_base64.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        aad.push(0);
        aad.extend_from_slice(platform_field.as_bytes());
    }
    Ok(aad)
}

fn wrap_additional_data(
    metadata: &VaultWrapMetadata,
    suite: WrapKeySourceSuite,
) -> Result<Vec<u8>, VaultProviderFailure> {
    let mut aad = canonical_wrap_context(metadata)?;
    aad.push(WRAP_FORMAT_VERSION);
    aad.push(suite.as_byte());
    Ok(aad)
}

pub fn compute_recovery_root_binding_mac(
    local_root: &LocalRootSecret,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<[u8; RECOVERY_ROOT_BINDING_MAC_LEN], VaultProviderFailure> {
    let (key, message) = recovery_root_binding_material(local_root, metadata, wrapped_root)?;
    let mut mac = <Sha256Hmac as hmac::KeyInit>::new_from_slice(key.as_ref()).map_err(
        |hmac::digest::InvalidLength| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::RecoveryBindingMacCreateKeyUnavailable,
            )
        },
    )?;
    mac.update(&message);
    let digest = mac.finalize().into_bytes();
    let mut binding = [0_u8; RECOVERY_ROOT_BINDING_MAC_LEN];
    binding.copy_from_slice(&digest);
    Ok(binding)
}

pub fn verify_recovery_root_binding_mac(
    local_root: &LocalRootSecret,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
    binding: &[u8],
) -> Result<(), VaultProviderFailure> {
    let (key, message) = recovery_root_binding_material(local_root, metadata, wrapped_root)?;
    let mut mac = <Sha256Hmac as hmac::KeyInit>::new_from_slice(key.as_ref()).map_err(
        |hmac::digest::InvalidLength| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::RecoveryBindingMacVerifyKeyUnavailable,
            )
        },
    )?;
    mac.update(&message);
    mac.verify_slice(binding).map_err(|hmac::digest::MacError| {
        VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryWrapBindingMismatch,
        )
    })
}

fn recovery_root_binding_material(
    local_root: &LocalRootSecret,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<(Zeroizing<[u8; 32]>, Vec<u8>), VaultProviderFailure> {
    if metadata.provider_kind != VaultProviderKind::Recovery {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryBindingProviderKindMismatch,
        ));
    }
    if metadata.portability_class != VaultPortabilityClass::Portable {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryBindingPortabilityMismatch,
        ));
    }
    if parse_wrapped_root(wrapped_root.expose_bytes())? != WrapKeySourceSuite::Bip39Recovery {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryWrapSuiteInvalid,
        ));
    }

    let key = local_root.derive(LocalRootDerivation::RecoveryRootBindingKey);

    let context = canonical_wrap_context(metadata)?;
    let mut message = Vec::with_capacity(
        RECOVERY_ROOT_BINDING_DOMAIN.len() + context.len() + wrapped_root.expose_bytes().len(),
    );
    message.extend_from_slice(RECOVERY_ROOT_BINDING_DOMAIN);
    message.extend_from_slice(&context);
    message.extend_from_slice(wrapped_root.expose_bytes());
    Ok((key, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_root_binding_covers_the_full_stored_blob() {
        let context = VaultProviderContext {
            account_subject: "account-a".to_string(),
            device_binding_id: "device-a".to_string(),
            provider_kind: VaultProviderKind::Recovery,
            portability_class: VaultPortabilityClass::Portable,
        };
        let metadata = VaultWrapMetadata {
            vault_id: "vault-a".to_string(),
            wrap_id: "vault-a::recovery".to_string(),
            provider_kind: VaultProviderKind::Recovery,
            portability_class: VaultPortabilityClass::Portable,
            root_generation: 1,
            public_metadata_json: serde_json::json!({
                "vaultId": "vault-a",
                "accountSubject": "account-a",
                "deviceBindingId": "device-a",
                "lineageId": "lineage-a",
            })
            .to_string(),
        };
        let local_root = LocalRootSecret::from_bytes(vec![7_u8; LOCAL_ROOT_LEN]).unwrap();
        let wrapped = wrap_local_root(&context, &[5_u8; 32], &local_root, &metadata).unwrap();
        let binding = compute_recovery_root_binding_mac(&local_root, &metadata, &wrapped).unwrap();
        verify_recovery_root_binding_mac(&local_root, &metadata, &wrapped, &binding)
            .expect("correct recovery binding should verify");

        let mut altered_blob = wrapped.expose_bytes().to_vec();
        let last = altered_blob.len() - 1;
        altered_blob[last] ^= 0x01;
        let altered_blob = WrappedLocalRoot::from_bytes(altered_blob).unwrap();
        assert_eq!(
            verify_recovery_root_binding_mac(&local_root, &metadata, &altered_blob, &binding,)
                .unwrap_err()
                .diagnostic_class()
                .as_str(),
            "recovery-wrap-binding-mismatch"
        );
    }
}
