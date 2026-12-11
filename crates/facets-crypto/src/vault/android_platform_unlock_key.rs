use base64::{engine::general_purpose::STANDARD, Engine as _};
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use zeroize::{Zeroize, Zeroizing};

use super::platform_unlock_key::PlatformUnlockPublicKey;
#[cfg(test)]
use super::wrap_cipher::unwrap_local_root;
use super::wrap_cipher::wrap_local_root;
use super::{
    compute_vault_lineage_id, LocalRootSecret, VaultDenialCategory, VaultPortabilityClass,
    VaultProviderContext, VaultProviderDiagnosticClass, VaultProviderFailure, VaultProviderKind,
    VaultWrapMetadata, WrappedLocalRoot,
};

pub(in crate::vault) const ANDROID_UNLOCK_WRAP_SECRET_LEN: usize = 32;
pub(in crate::vault) const ANDROID_UNLOCK_GCM_IV_LEN: usize = 12;
pub(in crate::vault) const ANDROID_UNLOCK_CHALLENGE_LEN: usize = 32;
const ANDROID_UNLOCK_KEY_ID_MAX_LEN: usize = 128;

fn android_unlock_failure(
    category: VaultDenialCategory,
    diagnostic: VaultProviderDiagnosticClass,
) -> VaultProviderFailure {
    VaultProviderFailure::new(category, diagnostic)
}

fn validate_key_id(key_id: &str) -> Result<(), VaultProviderFailure> {
    if key_id.is_empty() {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank,
        ));
    }
    if key_id.len() > ANDROID_UNLOCK_KEY_ID_MAX_LEN {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockKeyIdTooLong,
        ));
    }
    Ok(())
}

pub(in crate::vault) struct AndroidUnlockWrapSecret {
    bytes: Zeroizing<[u8; ANDROID_UNLOCK_WRAP_SECRET_LEN]>,
}

impl AndroidUnlockWrapSecret {
    pub(in crate::vault) fn generate() -> Self {
        let mut bytes = [0_u8; ANDROID_UNLOCK_WRAP_SECRET_LEN];
        facets_clock_entropy::fill_bytes(&mut bytes);
        Self {
            bytes: Zeroizing::new(bytes),
        }
    }

    pub(in crate::vault) fn to_base64(&self) -> Zeroizing<String> {
        Zeroizing::new(STANDARD.encode(self.bytes.as_slice()))
    }

    pub(in crate::vault) fn from_bytes(mut raw: Vec<u8>) -> Result<Self, VaultProviderFailure> {
        if raw.len() != ANDROID_UNLOCK_WRAP_SECRET_LEN {
            raw.zeroize();
            return Err(android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockSecretInvalid,
            ));
        }
        let mut fixed = [0_u8; ANDROID_UNLOCK_WRAP_SECRET_LEN];
        fixed.copy_from_slice(&raw);
        raw.zeroize();
        Ok(Self {
            bytes: Zeroizing::new(fixed),
        })
    }

    pub(in crate::vault) fn expose_bytes(&self) -> &[u8; ANDROID_UNLOCK_WRAP_SECRET_LEN] {
        &self.bytes
    }
}

fn pending_wrap_secrets() -> &'static Mutex<HashMap<String, AndroidUnlockWrapSecret>> {
    static PENDING: OnceLock<Mutex<HashMap<String, AndroidUnlockWrapSecret>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::vault) fn stage_android_unlock_wrap_secret(
    key_id: &str,
    secret: AndroidUnlockWrapSecret,
) {
    let mut guard = match pending_wrap_secrets().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.insert(key_id.to_owned(), secret);
}

pub(in crate::vault) fn peek_android_unlock_wrap_secret_base64(
    key_id: &str,
) -> Option<Zeroizing<String>> {
    let guard = match pending_wrap_secrets().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.get(key_id).map(AndroidUnlockWrapSecret::to_base64)
}

pub(in crate::vault) fn take_android_unlock_wrap_secret(
    key_id: &str,
) -> Option<AndroidUnlockWrapSecret> {
    let mut guard = match pending_wrap_secrets().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.remove(key_id)
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::vault) struct AndroidUnlockKeyCreation {
    key_id: String,
    signing_public_key: PlatformUnlockPublicKey,
    wrapped_kek_iv: [u8; ANDROID_UNLOCK_GCM_IV_LEN],
    wrapped_kek_ciphertext: Vec<u8>,
}

impl AndroidUnlockKeyCreation {
    pub(in crate::vault) fn new(
        key_id: impl Into<String>,
        signing_public_key: PlatformUnlockPublicKey,
        wrapped_kek_iv: [u8; ANDROID_UNLOCK_GCM_IV_LEN],
        wrapped_kek_ciphertext: Vec<u8>,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = key_id.into();
        validate_key_id(&key_id)?;
        if wrapped_kek_ciphertext.len() < ANDROID_UNLOCK_WRAP_SECRET_LEN + 16 {
            return Err(android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
            ));
        }
        Ok(Self {
            key_id,
            signing_public_key,
            wrapped_kek_iv,
            wrapped_kek_ciphertext,
        })
    }

    pub(in crate::vault) fn key_id(&self) -> &str {
        &self.key_id
    }

    pub(in crate::vault) fn signing_public_key(&self) -> &PlatformUnlockPublicKey {
        &self.signing_public_key
    }

    pub(in crate::vault) fn wrapped_kek_iv_base64(&self) -> String {
        STANDARD.encode(self.wrapped_kek_iv)
    }

    pub(in crate::vault) fn wrapped_kek_ciphertext_base64(&self) -> String {
        STANDARD.encode(&self.wrapped_kek_ciphertext)
    }
}

impl std::fmt::Debug for AndroidUnlockKeyCreation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AndroidUnlockKeyCreation")
            .field("key_id", &self.key_id)
            .field("signing_public_key", &self.signing_public_key)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AndroidUnlockWrapEnvelope {
    pub key_id: String,
    pub iv_base64: String,
    pub ciphertext_base64: String,
    pub signing_public_key: PlatformUnlockPublicKey,
}

impl AndroidUnlockWrapEnvelope {
    pub(in crate::vault) fn from_metadata(
        metadata: &VaultWrapMetadata,
    ) -> Result<Self, VaultProviderFailure> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PublicMeta {
            platform_unlock_key_id: String,
            android_wrapped_key_iv_base64: String,
            android_wrapped_key_ciphertext_base64: String,
            android_signing_public_key_base64: String,
        }
        let parsed: PublicMeta =
            serde_json::from_str(&metadata.public_metadata_json).map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::ProviderUnavailable,
                    VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
                )
            })?;
        validate_key_id(&parsed.platform_unlock_key_id)?;
        let iv = STANDARD
            .decode(&parsed.android_wrapped_key_iv_base64)
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::ProviderUnavailable,
                    VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
                )
            })?;
        if iv.len() != ANDROID_UNLOCK_GCM_IV_LEN {
            return Err(android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
            ));
        }
        let ciphertext = STANDARD
            .decode(&parsed.android_wrapped_key_ciphertext_base64)
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::ProviderUnavailable,
                    VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
                )
            })?;
        if ciphertext.len() < ANDROID_UNLOCK_WRAP_SECRET_LEN + 16 {
            return Err(android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
            ));
        }
        let signing_public_key = parse_sec1_public_key_base64(
            &parsed.android_signing_public_key_base64,
            VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData,
        )?;
        Ok(Self {
            key_id: parsed.platform_unlock_key_id,
            iv_base64: parsed.android_wrapped_key_iv_base64,
            ciphertext_base64: parsed.android_wrapped_key_ciphertext_base64,
            signing_public_key,
        })
    }
}

pub(in crate::vault) fn wrap_local_root_for_android_unlock_key(
    created: &AndroidUnlockKeyCreation,
    wrap_secret: &AndroidUnlockWrapSecret,
    account_subject: &str,
    device_binding_id: &str,
    vault_id: &str,
    root_generation: u64,
    local_root: &LocalRootSecret,
) -> Result<(WrappedLocalRoot, VaultWrapMetadata), VaultProviderFailure> {
    let context = VaultProviderContext {
        account_subject: account_subject.to_owned(),
        device_binding_id: device_binding_id.to_owned(),
        provider_kind: VaultProviderKind::LocalDevice,
        portability_class: VaultPortabilityClass::DeviceBound,
    };
    let metadata = VaultWrapMetadata {
        wrap_id: format!(
            "{vault_id}::{}::generation-{root_generation}",
            VaultProviderKind::LocalDevice.as_str()
        ),
        vault_id: vault_id.to_owned(),
        provider_kind: VaultProviderKind::LocalDevice,
        portability_class: VaultPortabilityClass::DeviceBound,
        root_generation,
        public_metadata_json: serde_json::json!({
            "vaultId": vault_id,
            "accountSubject": account_subject,
            "deviceBindingId": device_binding_id,
            "lineageId": compute_vault_lineage_id(local_root),
            "platformUnlockMode": "android-keystore-aes-gcm-ecdsa-v1",
            "platformUnlockKeyId": created.key_id(),
            "androidWrappedKeyIvBase64": created.wrapped_kek_iv_base64(),
            "androidWrappedKeyCiphertextBase64": created.wrapped_kek_ciphertext_base64(),
            "androidSigningPublicKeyBase64": created.signing_public_key().to_base64(),
        })
        .to_string(),
    };
    wrap_local_root(&context, wrap_secret.expose_bytes(), local_root, &metadata)
        .map(|wrapped| (wrapped, metadata))
}

#[cfg(test)]
pub(in crate::vault) fn unwrap_local_root_with_android_unlock_key(
    context: &VaultProviderContext,
    wrap_secret: &AndroidUnlockWrapSecret,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<LocalRootSecret, VaultProviderFailure> {
    unwrap_local_root(context, wrap_secret.expose_bytes(), metadata, wrapped_root).map_err(
        |failure| {
            if failure.diagnostic_class() == VaultProviderDiagnosticClass::WrapDecryptionFailed {
                android_unlock_failure(
                    VaultDenialCategory::PortableRecoveryRequired,
                    VaultProviderDiagnosticClass::WrapDecryptionFailed,
                )
            } else {
                failure
            }
        },
    )
}

pub(in crate::vault) struct AndroidUnlockChallenge {
    key_id: String,
    nonce: [u8; ANDROID_UNLOCK_CHALLENGE_LEN],
}

impl AndroidUnlockChallenge {
    pub(in crate::vault) fn issue(key_id: impl Into<String>) -> Result<Self, VaultProviderFailure> {
        let key_id = key_id.into();
        validate_key_id(&key_id)?;
        let mut nonce = [0_u8; ANDROID_UNLOCK_CHALLENGE_LEN];
        facets_clock_entropy::fill_bytes(&mut nonce);
        Ok(Self { key_id, nonce })
    }

    pub(in crate::vault) fn challenge_base64(&self) -> String {
        STANDARD.encode(self.nonce)
    }

    pub(in crate::vault) fn verify(
        &self,
        signing_public_key: &PlatformUnlockPublicKey,
        response_bytes: &[u8],
    ) -> Result<(), VaultProviderFailure> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Envelope {
            status: String,
            payload: Option<Payload>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Payload {
            key_id: String,
            challenge_base64: String,
            signature_base64: String,
        }
        let envelope: Envelope = serde_json::from_slice(response_bytes).map_err(|error| {
            drop(error);
            android_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseSyntax,
            )
        })?;
        if envelope.status != "ok" {
            return Err(android_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData,
            ));
        }
        let Some(payload) = envelope.payload else {
            return Err(android_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData,
            ));
        };
        if payload.key_id != self.key_id || payload.challenge_base64 != self.challenge_base64() {
            return Err(android_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                VaultProviderDiagnosticClass::PlatformUnlockProofPeerMismatch,
            ));
        }
        let sig_bytes = STANDARD
            .decode(&payload.signature_base64)
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::PlatformUnlockRequired,
                    VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData,
                )
            })?;
        let signature = Signature::from_der(&sig_bytes)
            .or_else(|_| Signature::from_slice(&sig_bytes))
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::PlatformUnlockRequired,
                    VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch,
                )
            })?;
        let verifying_key = VerifyingKey::from_sec1_bytes(signing_public_key.sec1_bytes())
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::PlatformUnlockRequired,
                    VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch,
                )
            })?;
        verifying_key
            .verify(&self.nonce, &signature)
            .map_err(|error| {
                drop(error);
                android_unlock_failure(
                    VaultDenialCategory::PlatformUnlockRequired,
                    VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch,
                )
            })
    }
}

impl std::fmt::Debug for AndroidUnlockChallenge {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AndroidUnlockChallenge")
            .field("key_id", &self.key_id)
            .field("nonce", &"redacted")
            .finish()
    }
}

pub(in crate::vault) fn android_unlock_key_creation_from_response(
    response_bytes: &[u8],
    expected_key_id: &str,
) -> Result<AndroidUnlockKeyCreation, VaultProviderFailure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Envelope {
        status: String,
        payload: Option<Payload>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Payload {
        key_id: String,
        signing_public_key_base64: String,
        wrapped_kek_iv_base64: String,
        wrapped_kek_ciphertext_base64: String,
    }
    let envelope: Envelope = serde_json::from_slice(response_bytes).map_err(|error| {
        drop(error);
        android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseSyntax,
        )
    })?;
    if envelope.status != "ok" {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
        ));
    }
    let Some(payload) = envelope.payload else {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
        ));
    };
    if payload.key_id != expected_key_id {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank,
        ));
    }
    let signing_public_key = parse_sec1_public_key_base64(
        &payload.signing_public_key_base64,
        VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
    )?;
    let iv_vec = STANDARD
        .decode(&payload.wrapped_kek_iv_base64)
        .map_err(|error| {
            drop(error);
            android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
            )
        })?;
    if iv_vec.len() != ANDROID_UNLOCK_GCM_IV_LEN {
        return Err(android_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
        ));
    }
    let mut iv = [0_u8; ANDROID_UNLOCK_GCM_IV_LEN];
    iv.copy_from_slice(&iv_vec);
    let ciphertext = STANDARD
        .decode(&payload.wrapped_kek_ciphertext_base64)
        .map_err(|error| {
            drop(error);
            android_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData,
            )
        })?;
    AndroidUnlockKeyCreation::new(payload.key_id, signing_public_key, iv, ciphertext)
}

pub(in crate::vault) fn android_unlock_unwrap_from_response(
    response_bytes: &[u8],
    expected_key_id: &str,
) -> Result<AndroidUnlockWrapSecret, VaultProviderFailure> {
    struct ZeroizingBase64(String);
    impl<'de> Deserialize<'de> for ZeroizingBase64 {
        fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            String::deserialize(deserializer).map(Self)
        }
    }
    impl Drop for ZeroizingBase64 {
        fn drop(&mut self) {
            self.0.zeroize();
        }
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Envelope {
        status: String,
        payload: Option<Payload>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Payload {
        key_id: String,
        wrap_secret_base64: ZeroizingBase64,
    }
    let envelope: Envelope = serde_json::from_slice(response_bytes).map_err(|error| {
        drop(error);
        android_unlock_failure(
            VaultDenialCategory::PlatformUnlockRequired,
            VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseSyntax,
        )
    })?;
    if envelope.status != "ok" {
        return Err(android_unlock_failure(
            VaultDenialCategory::PlatformUnlockRequired,
            VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData,
        ));
    }
    let Some(payload) = envelope.payload else {
        return Err(android_unlock_failure(
            VaultDenialCategory::PlatformUnlockRequired,
            VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData,
        ));
    };
    if payload.key_id != expected_key_id {
        return Err(android_unlock_failure(
            VaultDenialCategory::PlatformUnlockRequired,
            VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank,
        ));
    }
    let decoded = STANDARD
        .decode(payload.wrap_secret_base64.0.as_bytes())
        .map_err(|error| {
            drop(error);
            android_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData,
            )
        })?;
    AndroidUnlockWrapSecret::from_bytes(decoded)
}

fn parse_sec1_public_key_base64(
    encoded: &str,
    diagnostic: VaultProviderDiagnosticClass,
) -> Result<PlatformUnlockPublicKey, VaultProviderFailure> {
    let bytes = STANDARD.decode(encoded).map_err(|error| {
        drop(error);
        android_unlock_failure(VaultDenialCategory::ProviderUnavailable, diagnostic)
    })?;
    let point =
        p256::PublicKey::from_sec1_bytes(&bytes).map_err(|p256::elliptic_curve::Error| {
            android_unlock_failure(VaultDenialCategory::ProviderUnavailable, diagnostic)
        })?;
    let uncompressed = point.to_encoded_point(false);
    PlatformUnlockPublicKey::from_sec1_bytes(uncompressed.as_bytes())
}
