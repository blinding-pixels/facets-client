use crate::digest::sha256;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use super::android_platform_unlock_key::{
    android_unlock_key_creation_from_response, android_unlock_unwrap_from_response,
    peek_android_unlock_wrap_secret_base64, stage_android_unlock_wrap_secret,
    take_android_unlock_wrap_secret, wrap_local_root_for_android_unlock_key,
    AndroidUnlockChallenge, AndroidUnlockKeyCreation, AndroidUnlockWrapEnvelope,
    AndroidUnlockWrapSecret,
};
use super::wrap_cipher::{unwrap_local_root, wrap_local_root, LOCAL_ROOT_LEN};
use super::{
    compute_vault_lineage_id, LocalRootSecret, ProvisionedVaultWrap, UnwrappedVaultRoot,
    VaultDenialCategory, VaultPortabilityClass, VaultProviderContext, VaultProviderFailure,
    VaultProviderKind, VaultWrapMetadata, VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot,
};

pub const PLATFORM_UNLOCK_PUBLIC_KEY_LEN: usize = 65;
const PLATFORM_UNLOCK_SECRET_LEN: usize = 32;
const PLATFORM_UNLOCK_KEY_ID_MAX_LEN: usize = 128;
const PLATFORM_UNLOCK_KEY_FINGERPRINT_PREFIX: &str = "p256-sha256:";

fn platform_unlock_failure(
    category: VaultDenialCategory,
    diagnostic: crate::VaultProviderDiagnosticClass,
) -> VaultProviderFailure {
    VaultProviderFailure::new(category, diagnostic)
}

#[derive(Clone, Copy)]
enum PlatformPublicKeyContext {
    Input,
    AnsweredPeer,
    WrapMetadata,
}

#[derive(Clone, Copy)]
enum PlatformPublicKeyCause {
    Base64InvalidByte,
    Base64InvalidLength,
    Base64InvalidLastSymbol,
    Base64InvalidPadding,
    LengthInvalid,
    PrefixInvalid,
    CurveInvalid,
}

fn platform_public_key_failure(
    context: PlatformPublicKeyContext,
    cause: PlatformPublicKeyCause,
) -> VaultProviderFailure {
    let diagnostic = match (context, cause) {
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::Base64InvalidByte) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidByte,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::Base64InvalidLength) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLength,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::Base64InvalidLastSymbol) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLastSymbol,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::Base64InvalidPadding) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidPadding,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::LengthInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyLengthInvalid,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::PrefixInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyPrefixInvalid,
        (PlatformPublicKeyContext::Input, PlatformPublicKeyCause::CurveInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyCurveInvalid,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::Base64InvalidByte) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidByte,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::Base64InvalidLength) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLength,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::Base64InvalidLastSymbol) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLastSymbol,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::Base64InvalidPadding) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidPadding,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::LengthInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyLengthInvalid,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::PrefixInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyPrefixInvalid,
        (PlatformPublicKeyContext::AnsweredPeer, PlatformPublicKeyCause::CurveInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyCurveInvalid,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::Base64InvalidByte) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidByte,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::Base64InvalidLength) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLength,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::Base64InvalidLastSymbol) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLastSymbol,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::Base64InvalidPadding) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidPadding,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::LengthInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyLengthInvalid,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::PrefixInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyPrefixInvalid,
        (PlatformPublicKeyContext::WrapMetadata, PlatformPublicKeyCause::CurveInvalid) => crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyCurveInvalid,
    };
    platform_unlock_failure(VaultDenialCategory::ProviderUnavailable, diagnostic)
}

fn parse_platform_public_key_sec1(
    bytes: &[u8],
    context: PlatformPublicKeyContext,
) -> Result<PlatformUnlockPublicKey, VaultProviderFailure> {
    if bytes.len() != PLATFORM_UNLOCK_PUBLIC_KEY_LEN {
        return Err(platform_public_key_failure(
            context,
            PlatformPublicKeyCause::LengthInvalid,
        ));
    }
    if bytes[0] != 0x04 {
        return Err(platform_public_key_failure(
            context,
            PlatformPublicKeyCause::PrefixInvalid,
        ));
    }
    let point =
        p256::PublicKey::from_sec1_bytes(bytes).map_err(|p256::elliptic_curve::Error| {
            platform_public_key_failure(context, PlatformPublicKeyCause::CurveInvalid)
        })?;
    Ok(PlatformUnlockPublicKey::from_point(&point))
}

fn parse_platform_public_key_base64(
    value: &str,
    context: PlatformPublicKeyContext,
) -> Result<PlatformUnlockPublicKey, VaultProviderFailure> {
    let bytes = STANDARD.decode(value).map_err(|error| {
        let cause = match error {
            base64::DecodeError::InvalidByte(..) => PlatformPublicKeyCause::Base64InvalidByte,
            base64::DecodeError::InvalidLength(..) => PlatformPublicKeyCause::Base64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => {
                PlatformPublicKeyCause::Base64InvalidLastSymbol
            }
            base64::DecodeError::InvalidPadding => PlatformPublicKeyCause::Base64InvalidPadding,
        };
        platform_public_key_failure(context, cause)
    })?;
    parse_platform_public_key_sec1(&bytes, context)
}

#[derive(Clone, PartialEq, Eq)]
pub struct PlatformUnlockPublicKey {
    sec1: Vec<u8>,
}

impl PlatformUnlockPublicKey {
    pub fn from_sec1_bytes(bytes: &[u8]) -> Result<Self, VaultProviderFailure> {
        parse_platform_public_key_sec1(bytes, PlatformPublicKeyContext::Input)
    }

    pub fn from_base64(value: &str) -> Result<Self, VaultProviderFailure> {
        parse_platform_public_key_base64(value, PlatformPublicKeyContext::Input)
    }

    pub(super) fn from_wrap_metadata_base64(value: &str) -> Result<Self, VaultProviderFailure> {
        parse_platform_public_key_base64(value, PlatformPublicKeyContext::WrapMetadata)
    }

    fn from_point(point: &p256::PublicKey) -> Self {
        Self {
            sec1: point.to_encoded_point(false).as_bytes().to_vec(),
        }
    }

    fn point(&self) -> Result<p256::PublicKey, VaultProviderFailure> {
        p256::PublicKey::from_sec1_bytes(&self.sec1).map_err(|p256::elliptic_curve::Error| {
            platform_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::PlatformUnlockRetainedPublicKeyCurveInvalid,
            )
        })
    }

    pub fn sec1_bytes(&self) -> &[u8] {
        &self.sec1
    }

    pub fn to_base64(&self) -> String {
        STANDARD.encode(&self.sec1)
    }

    pub fn fingerprint(&self) -> String {
        format!(
            "{PLATFORM_UNLOCK_KEY_FINGERPRINT_PREFIX}{}",
            STANDARD.encode(sha256(&self.sec1))
        )
    }
}

impl std::fmt::Debug for PlatformUnlockPublicKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockPublicKey")
            .field("fingerprint", &self.fingerprint())
            .finish()
    }
}

pub struct PlatformUnlockSecret {
    bytes: Zeroizing<[u8; PLATFORM_UNLOCK_SECRET_LEN]>,
}

impl PlatformUnlockSecret {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VaultProviderFailure> {
        let bytes: [u8; PLATFORM_UNLOCK_SECRET_LEN] =
            bytes
                .try_into()
                .map_err(|std::array::TryFromSliceError { .. }| {
                    platform_unlock_failure(
                        VaultDenialCategory::ProviderUnavailable,
                        crate::VaultProviderDiagnosticClass::PlatformUnlockSecretInvalid,
                    )
                })?;
        Ok(Self {
            bytes: Zeroizing::new(bytes),
        })
    }

    fn agreed(
        secret: &p256::SecretKey,
        peer: &PlatformUnlockPublicKey,
    ) -> Result<Self, VaultProviderFailure> {
        let shared =
            p256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), peer.point()?.as_affine());
        Self::from_bytes(shared.raw_secret_bytes().as_slice())
    }

    pub(in crate::vault) fn expose_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }
}

impl std::fmt::Debug for PlatformUnlockSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockSecret")
            .field("bytes", &"redacted")
            .finish()
    }
}

fn validate_key_id(key_id: &str) -> Result<(), VaultProviderFailure> {
    if key_id.trim().is_empty() {
        return Err(platform_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank,
        ));
    }
    if key_id.len() > PLATFORM_UNLOCK_KEY_ID_MAX_LEN {
        return Err(platform_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::PlatformUnlockKeyIdTooLong,
        ));
    }
    if key_id.chars().any(char::is_control) {
        return Err(platform_unlock_failure(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::PlatformUnlockKeyIdControlCharacter,
        ));
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq)]
pub struct PlatformUnlockKeyCreation {
    key_id: String,
    public_key: PlatformUnlockPublicKey,
    android: Option<AndroidUnlockKeyCreation>,
}

impl PlatformUnlockKeyCreation {
    pub fn new(
        key_id: impl Into<String>,
        public_key: PlatformUnlockPublicKey,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = key_id.into();
        validate_key_id(&key_id)?;
        Ok(Self {
            key_id,
            public_key,
            android: None,
        })
    }

    pub(in crate::vault) fn from_android(
        created: AndroidUnlockKeyCreation,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = created.key_id().to_owned();
        validate_key_id(&key_id)?;
        let public_key = created.signing_public_key().clone();
        Ok(Self {
            key_id,
            public_key,
            android: Some(created),
        })
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn public_key(&self) -> &PlatformUnlockPublicKey {
        &self.public_key
    }

    pub fn stage_android_wrap_secret(key_id: &str) {
        stage_android_unlock_wrap_secret(key_id, AndroidUnlockWrapSecret::generate());
    }

    pub fn staged_android_wrap_secret_base64(key_id: &str) -> Option<Zeroizing<String>> {
        peek_android_unlock_wrap_secret_base64(key_id)
    }
}

impl std::fmt::Debug for PlatformUnlockKeyCreation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockKeyCreation")
            .field("key_id", &"redacted")
            .field("public_key", &self.public_key)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PlatformUnlockPeer {
    key_id: String,
    peer_public_key: PlatformUnlockPublicKey,
    android_envelope: Option<AndroidUnlockWrapEnvelope>,
}

impl PlatformUnlockPeer {
    pub fn new(
        key_id: impl Into<String>,
        peer_public_key: PlatformUnlockPublicKey,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = key_id.into();
        validate_key_id(&key_id)?;
        Ok(Self {
            key_id,
            peer_public_key,
            android_envelope: None,
        })
    }

    pub fn for_android_envelope(
        envelope: AndroidUnlockWrapEnvelope,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = envelope.key_id.clone();
        validate_key_id(&key_id)?;
        let peer_public_key = envelope.signing_public_key.clone();
        Ok(Self {
            key_id,
            peer_public_key,
            android_envelope: Some(envelope),
        })
    }

    pub fn for_wrap(metadata: &VaultWrapMetadata) -> Result<Self, VaultProviderFailure> {
        if metadata.provider_kind != VaultProviderKind::LocalDevice {
            return Err(platform_unlock_failure(
                VaultDenialCategory::PortableRecoveryRequired,
                crate::VaultProviderDiagnosticClass::PlatformUnlockWrapProviderKindMismatch,
            ));
        }
        if metadata.portability_class != VaultPortabilityClass::DeviceBound {
            return Err(platform_unlock_failure(
                VaultDenialCategory::PortableRecoveryRequired,
                crate::VaultProviderDiagnosticClass::PlatformUnlockWrapPortabilityMismatch,
            ));
        }
        if metadata
            .public_metadata_json
            .contains("\"androidWrappedKeyIvBase64\"")
        {
            let envelope = AndroidUnlockWrapEnvelope::from_metadata(metadata)?;
            return Self::for_android_envelope(envelope);
        }
        let view = serde_json::from_str::<PlatformWrapMetadataView>(&metadata.public_metadata_json)
            .map_err(|error| {
                let diagnostic = match error.classify() {
                    serde_json::error::Category::Io => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonIo
                    }
                    serde_json::error::Category::Syntax => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonSyntax
                    }
                    serde_json::error::Category::Data => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData
                    }
                    serde_json::error::Category::Eof => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonEof
                    }
                };
                platform_unlock_failure(VaultDenialCategory::ProviderUnavailable, diagnostic)
            })?;
        Self::new(
            view.platform_unlock_key_id,
            PlatformUnlockPublicKey::from_base64(&view.ephemeral_public_key_base64)?,
        )
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn peer_public_key(&self) -> &PlatformUnlockPublicKey {
        &self.peer_public_key
    }

    pub fn android_envelope(&self) -> Option<&AndroidUnlockWrapEnvelope> {
        self.android_envelope.as_ref()
    }
}

impl std::fmt::Debug for PlatformUnlockPeer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockPeer")
            .field("key_id", &"redacted")
            .field("peer_public_key", &self.peer_public_key)
            .finish()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformWrapMetadataView {
    platform_unlock_key_id: String,
    ephemeral_public_key_base64: String,
}

pub struct PlatformUnlockDerivation {
    peer: PlatformUnlockPeer,
    secret: PlatformUnlockSecret,
    android_challenge_response: Option<Vec<u8>>,
}

impl PlatformUnlockDerivation {
    pub fn new(peer: PlatformUnlockPeer, secret: PlatformUnlockSecret) -> Self {
        Self {
            peer,
            secret,
            android_challenge_response: None,
        }
    }

    fn for_android_challenge(peer: PlatformUnlockPeer, response: Vec<u8>) -> Self {
        Self {
            peer,
            secret: PlatformUnlockSecret {
                bytes: Zeroizing::new([0_u8; PLATFORM_UNLOCK_SECRET_LEN]),
            },
            android_challenge_response: Some(response),
        }
    }

    pub fn peer(&self) -> &PlatformUnlockPeer {
        &self.peer
    }

    pub fn into_secret(self) -> PlatformUnlockSecret {
        self.secret
    }
}

impl std::fmt::Debug for PlatformUnlockDerivation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockDerivation")
            .field("peer", &self.peer)
            .field("secret", &"redacted")
            .finish()
    }
}

pub struct PlatformUnlockChallenge {
    ephemeral: p256::SecretKey,
    android: Option<AndroidUnlockChallenge>,
    peer: PlatformUnlockPeer,
}

impl PlatformUnlockChallenge {
    pub fn issue(key_id: impl Into<String>) -> Result<Self, VaultProviderFailure> {
        let ephemeral = p256::SecretKey::random(&mut facets_clock_entropy::OsEntropy);
        let peer = PlatformUnlockPeer::new(
            key_id,
            PlatformUnlockPublicKey::from_point(&ephemeral.public_key()),
        )?;
        Ok(Self {
            ephemeral,
            android: None,
            peer,
        })
    }

    pub fn issue_android(
        key_id: impl Into<String>,
        signing_public_key: PlatformUnlockPublicKey,
    ) -> Result<Self, VaultProviderFailure> {
        let key_id = key_id.into();
        let ephemeral = p256::SecretKey::random(&mut facets_clock_entropy::OsEntropy);
        let challenge = AndroidUnlockChallenge::issue(&key_id)?;
        let peer = PlatformUnlockPeer::new(key_id, signing_public_key)?;
        Ok(Self {
            ephemeral,
            android: Some(challenge),
            peer,
        })
    }

    pub fn peer(&self) -> &PlatformUnlockPeer {
        &self.peer
    }

    pub fn challenge_base64(&self) -> String {
        if let Some(android) = &self.android {
            android.challenge_base64()
        } else {
            self.peer.peer_public_key().to_base64()
        }
    }

    pub fn is_android(&self) -> bool {
        self.android.is_some()
    }

    pub fn verify(
        self,
        platform_public_key: &PlatformUnlockPublicKey,
        answer: &PlatformUnlockDerivation,
    ) -> Result<(), VaultProviderFailure> {
        if answer.peer != self.peer {
            return Err(platform_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                crate::VaultProviderDiagnosticClass::PlatformUnlockProofPeerMismatch,
            ));
        }
        if let Some(android) = self.android {
            let response = answer
                .android_challenge_response
                .as_deref()
                .unwrap_or_default();
            return android.verify(platform_public_key, response);
        }
        let expected = PlatformUnlockSecret::agreed(&self.ephemeral, platform_public_key)?;
        if bool::from(expected.expose_bytes().ct_eq(answer.secret.expose_bytes())) {
            Ok(())
        } else {
            Err(platform_unlock_failure(
                VaultDenialCategory::PlatformUnlockRequired,
                crate::VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch,
            ))
        }
    }
}

impl std::fmt::Debug for PlatformUnlockChallenge {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockChallenge")
            .field("ephemeral", &"redacted")
            .field("peer", &self.peer)
            .finish()
    }
}

pub trait PlatformUnlockMaterialSource: Send + Sync {
    fn created_platform_unlock_key(
        &self,
    ) -> Result<PlatformUnlockKeyCreation, VaultProviderFailure>;

    fn platform_unlock_secret(
        &self,
        peer: &PlatformUnlockPeer,
    ) -> Result<PlatformUnlockSecret, VaultProviderFailure>;
}

#[derive(Clone)]
pub struct PlatformUnlockProviderConfig {
    inner: Arc<Mutex<PlatformUnlockProviderConfigState>>,
}

#[derive(Clone, PartialEq, Eq)]
struct PlatformUnlockProviderConfigState {
    account_subject: Arc<str>,
    device_binding_id: Arc<str>,
}

impl std::fmt::Debug for PlatformUnlockProviderConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformUnlockProviderConfig")
            .field("account_subject", &"redacted")
            .field("device_binding_id", &"redacted")
            .finish()
    }
}

impl PlatformUnlockProviderConfig {
    pub fn new(account_subject: Arc<str>, device_binding_id: Arc<str>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(PlatformUnlockProviderConfigState {
                account_subject,
                device_binding_id,
            })),
        }
    }

    fn context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        let state = self
            .inner
            .lock()
            .map_err(|poisoned| {
                drop(poisoned.into_inner());
                platform_unlock_failure(
                    VaultDenialCategory::ProviderUnavailable,
                    crate::VaultProviderDiagnosticClass::PlatformUnlockContextReadPoisoned,
                )
            })?
            .clone();
        if state.account_subject.trim().is_empty() {
            return Err(platform_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::PlatformUnlockContextAccountRequired,
            ));
        }
        if state.device_binding_id.trim().is_empty() {
            return Err(platform_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::PlatformUnlockContextDeviceRequired,
            ));
        }
        Ok(VaultProviderContext {
            account_subject: state.account_subject.to_string(),
            device_binding_id: state.device_binding_id.to_string(),
            provider_kind: VaultProviderKind::LocalDevice,
            portability_class: VaultPortabilityClass::DeviceBound,
        })
    }

    pub fn set_bootstrap_context(
        &self,
        account_subject: impl Into<Arc<str>>,
        device_binding_id: impl Into<Arc<str>>,
    ) -> Result<(), VaultProviderFailure> {
        let mut state = self.inner.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            platform_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::PlatformUnlockContextWritePoisoned,
            )
        })?;
        state.account_subject = account_subject.into();
        state.device_binding_id = device_binding_id.into();
        Ok(())
    }
}

#[derive(Debug)]
pub struct PlatformUnlockVaultProvider<S> {
    config: PlatformUnlockProviderConfig,
    source: S,
}

impl<S> PlatformUnlockVaultProvider<S> {
    pub fn new(config: PlatformUnlockProviderConfig, source: S) -> Self {
        Self { config, source }
    }
}

impl<S: PlatformUnlockMaterialSource> VaultWrapProvider for PlatformUnlockVaultProvider<S> {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        self.config.context()
    }

    fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), VaultProviderFailure> {
        self.config.set_bootstrap_context(
            Arc::<str>::from(account_subject),
            Arc::<str>::from(device_binding_id),
        )
    }

    fn provision_wrap(
        &self,
        request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        let context = self.config.context()?;
        if request.account_subject != context.account_subject {
            return Err(platform_unlock_failure(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::PlatformUnlockProvisionAccountMismatch,
            ));
        }
        let created = self.source.created_platform_unlock_key()?;
        let mut local_root_bytes = vec![0_u8; LOCAL_ROOT_LEN];
        facets_clock_entropy::fill_bytes(&mut local_root_bytes);
        let local_root = LocalRootSecret::from_bytes(local_root_bytes)?;
        let (wrapped_root, metadata) = wrap_local_root_for_platform_unlock_key(
            &created,
            &context.account_subject,
            &context.device_binding_id,
            &request.vault_id,
            1,
            &local_root,
        )?;
        Ok(ProvisionedVaultWrap {
            local_root,
            wrapped_root,
            metadata,
        })
    }

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        let context = self.config.context()?;
        if account_subject != context.account_subject {
            return Err(platform_unlock_failure(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::PlatformUnlockUnwrapAccountMismatch,
            ));
        }
        let peer = PlatformUnlockPeer::for_wrap(metadata)?;
        let secret = self.source.platform_unlock_secret(&peer)?;
        let local_root = unwrap_local_root(&context, secret.expose_bytes(), metadata, wrapped_root)
            .map_err(|failure| {
                if failure.diagnostic_class()
                    == crate::VaultProviderDiagnosticClass::WrapDecryptionFailed
                {
                    platform_unlock_failure(
                        VaultDenialCategory::PortableRecoveryRequired,
                        crate::VaultProviderDiagnosticClass::WrapDecryptionFailed,
                    )
                } else {
                    failure
                }
            })?;
        Ok(UnwrappedVaultRoot { local_root })
    }
}

pub fn wrap_local_root_for_platform_unlock_key(
    created: &PlatformUnlockKeyCreation,
    account_subject: &str,
    device_binding_id: &str,
    vault_id: &str,
    root_generation: u64,
    local_root: &LocalRootSecret,
) -> Result<(WrappedLocalRoot, VaultWrapMetadata), VaultProviderFailure> {
    if let Some(android) = &created.android {
        let wrap_secret = take_android_unlock_wrap_secret(android.key_id()).ok_or_else(|| {
            platform_unlock_failure(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::PlatformUnlockStagedDerivationMissing,
            )
        })?;
        return wrap_local_root_for_android_unlock_key(
            android,
            &wrap_secret,
            account_subject,
            device_binding_id,
            vault_id,
            root_generation,
            local_root,
        );
    }
    let context = VaultProviderContext {
        account_subject: account_subject.to_string(),
        device_binding_id: device_binding_id.to_string(),
        provider_kind: VaultProviderKind::LocalDevice,
        portability_class: VaultPortabilityClass::DeviceBound,
    };
    let ephemeral = p256::SecretKey::random(&mut facets_clock_entropy::OsEntropy);
    let ephemeral_public = PlatformUnlockPublicKey::from_point(&ephemeral.public_key());
    let secret = PlatformUnlockSecret::agreed(&ephemeral, created.public_key())?;
    drop(ephemeral);
    let metadata = VaultWrapMetadata {
        wrap_id: format!(
            "{vault_id}::{}::generation-{root_generation}",
            VaultProviderKind::LocalDevice.as_str()
        ),
        vault_id: vault_id.to_string(),
        provider_kind: VaultProviderKind::LocalDevice,
        portability_class: VaultPortabilityClass::DeviceBound,
        root_generation,
        public_metadata_json: serde_json::json!({
            "vaultId": vault_id,
            "accountSubject": account_subject,
            "deviceBindingId": device_binding_id,
            "lineageId": compute_vault_lineage_id(local_root),
            "platformUnlockKeyId": created.key_id(),
            "ephemeralPublicKeyBase64": ephemeral_public.to_base64(),
        })
        .to_string(),
    };
    wrap_local_root(&context, secret.expose_bytes(), local_root, &metadata)
        .map(|wrapped| (wrapped, metadata))
}

fn platform_unlock_response_failure(
    cause: crate::VaultProviderDiagnosticClass,
) -> VaultProviderFailure {
    platform_unlock_failure(VaultDenialCategory::ProviderUnavailable, cause)
}

struct ZeroizingResponseString(String);

impl<'de> Deserialize<'de> for ZeroizingResponseString {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self)
    }
}

impl Drop for ZeroizingResponseString {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Deserialize)]
struct PlatformUnlockResponseWire<T> {
    payload: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlatformUnlockKeyCreatedWire {
    key_id: String,
    public_key_base64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlatformUnlockUnwrappedWire {
    key_id: String,
    peer_public_key_base64: String,
    shared_secret_base64: ZeroizingResponseString,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlatformUnlockSignedWire {
    key_id: String,
    challenge_base64: String,
    signature_base64: ZeroizingResponseString,
}

pub fn platform_unlock_key_creation_from_response(
    response: &[u8],
    expected_key_id: &str,
) -> Result<PlatformUnlockKeyCreation, VaultProviderFailure> {
    if response
        .windows(b"wrappedKekIvBase64".len())
        .any(|window| window == b"wrappedKekIvBase64")
    {
        let created = android_unlock_key_creation_from_response(response, expected_key_id)?;
        return PlatformUnlockKeyCreation::from_android(created);
    }
    let wire = serde_json::from_slice::<PlatformUnlockResponseWire<PlatformUnlockKeyCreatedWire>>(
        response,
    )
    .map_err(|error| {
        platform_unlock_response_failure(match error.classify() {
            serde_json::error::Category::Io => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseIo
            }
            serde_json::error::Category::Syntax => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseSyntax
            }
            serde_json::error::Category::Data => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData
            }
            serde_json::error::Category::Eof => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseEof
            }
        })
    })?
    .payload;
    if wire.key_id != expected_key_id {
        return Err(platform_unlock_response_failure(
            crate::VaultProviderDiagnosticClass::PlatformUnlockCreatedKeyIdMismatch,
        ));
    }
    PlatformUnlockKeyCreation::new(
        wire.key_id,
        PlatformUnlockPublicKey::from_base64(&wire.public_key_base64)?,
    )
}

fn answer_for_peer(
    peer: &PlatformUnlockPeer,
    key_id: &str,
    answered_peer_base64: &str,
    secret_base64: &ZeroizingResponseString,
) -> Result<PlatformUnlockDerivation, VaultProviderFailure> {
    let answered_peer = parse_platform_public_key_base64(
        answered_peer_base64,
        PlatformPublicKeyContext::AnsweredPeer,
    )?;
    if key_id != peer.key_id() {
        return Err(platform_unlock_response_failure(
            crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerKeyIdMismatch,
        ));
    }
    if &answered_peer != peer.peer_public_key() {
        return Err(platform_unlock_response_failure(
            crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerMismatch,
        ));
    }
    let secret = Zeroizing::new(STANDARD.decode(&secret_base64.0).map_err(|error| {
        platform_unlock_response_failure(match error {
            base64::DecodeError::InvalidByte(..) => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidByte
            }
            base64::DecodeError::InvalidLength(..) => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLength
            }
            base64::DecodeError::InvalidLastSymbol(..) => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLastSymbol
            }
            base64::DecodeError::InvalidPadding => {
                crate::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidPadding
            }
        })
    })?);
    Ok(PlatformUnlockDerivation::new(
        peer.clone(),
        PlatformUnlockSecret::from_bytes(&secret)?,
    ))
}

pub fn platform_unlock_unwrap_from_response(
    response: &[u8],
    wrap_peer: &PlatformUnlockPeer,
) -> Result<PlatformUnlockDerivation, VaultProviderFailure> {
    if wrap_peer.android_envelope().is_some() {
        let secret = android_unlock_unwrap_from_response(response, wrap_peer.key_id())?;
        return Ok(PlatformUnlockDerivation::new(
            wrap_peer.clone(),
            PlatformUnlockSecret::from_bytes(secret.expose_bytes())?,
        ));
    }
    let wire =
        serde_json::from_slice::<PlatformUnlockResponseWire<PlatformUnlockUnwrappedWire>>(response)
            .map_err(|error| {
                platform_unlock_response_failure(match error.classify() {
                    serde_json::error::Category::Io => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseIo
                    }
                    serde_json::error::Category::Syntax => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseSyntax
                    }
                    serde_json::error::Category::Data => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData
                    }
                    serde_json::error::Category::Eof => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseEof
                    }
                })
            })?
            .payload;
    answer_for_peer(
        wrap_peer,
        &wire.key_id,
        &wire.peer_public_key_base64,
        &wire.shared_secret_base64,
    )
}

pub fn platform_unlock_challenge_answer_from_response(
    response: &[u8],
    challenge: &PlatformUnlockChallenge,
) -> Result<PlatformUnlockDerivation, VaultProviderFailure> {
    if challenge.is_android() {
        return Ok(PlatformUnlockDerivation::for_android_challenge(
            challenge.peer().clone(),
            response.to_vec(),
        ));
    }
    let wire =
        serde_json::from_slice::<PlatformUnlockResponseWire<PlatformUnlockSignedWire>>(response)
            .map_err(|error| {
                platform_unlock_response_failure(match error.classify() {
                    serde_json::error::Category::Io => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseIo
                    }
                    serde_json::error::Category::Syntax => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseSyntax
                    }
                    serde_json::error::Category::Data => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData
                    }
                    serde_json::error::Category::Eof => {
                        crate::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseEof
                    }
                })
            })?
            .payload;
    answer_for_peer(
        challenge.peer(),
        &wire.key_id,
        &wire.challenge_base64,
        &wire.signature_base64,
    )
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) struct SoftwarePlatformUnlockKey {
    secret: p256::SecretKey,
}

#[cfg(any(test, feature = "test-support"))]
impl SoftwarePlatformUnlockKey {
    pub(crate) fn from_seed(seed: &[u8]) -> Self {
        let mut counter = 0_u32;
        loop {
            let mut info = b"facets-software-platform-unlock-key-v1".to_vec();
            info.extend_from_slice(&counter.to_be_bytes());
            let candidate = crate::digest::hkdf_sha256_32(None, seed, &info);
            if let Ok(secret) = p256::SecretKey::from_slice(candidate.as_slice()) {
                return Self { secret };
            }
            counter += 1;
        }
    }

    pub(crate) fn public_key(&self) -> PlatformUnlockPublicKey {
        PlatformUnlockPublicKey::from_point(&self.secret.public_key())
    }

    pub(crate) fn derive(
        &self,
        peer: &PlatformUnlockPublicKey,
    ) -> Result<PlatformUnlockSecret, VaultProviderFailure> {
        PlatformUnlockSecret::agreed(&self.secret, peer)
    }

    fn agreed_base64(
        &self,
        peer: &PlatformUnlockPublicKey,
    ) -> Result<String, VaultProviderFailure> {
        Ok(STANDARD.encode(self.derive(peer)?.expose_bytes()))
    }

    pub(crate) fn created_response(&self, key_id: &str) -> Vec<u8> {
        serde_json::json!({
            "status": "ok",
            "payload": { "keyId": key_id, "publicKeyBase64": self.public_key().to_base64() },
        })
        .to_string()
        .into_bytes()
    }

    pub(crate) fn unwrap_response(
        &self,
        wrap_peer: &PlatformUnlockPeer,
    ) -> Result<Vec<u8>, VaultProviderFailure> {
        let peer = wrap_peer.peer_public_key();
        Ok(serde_json::json!({
            "status": "ok",
            "payload": {
                "keyId": wrap_peer.key_id(),
                "peerPublicKeyBase64": peer.to_base64(),
                "sharedSecretBase64": self.agreed_base64(peer)?,
            },
        })
        .to_string()
        .into_bytes())
    }

    pub(crate) fn challenge_response(
        &self,
        challenge: &PlatformUnlockChallenge,
    ) -> Result<Vec<u8>, VaultProviderFailure> {
        let peer = challenge.peer();
        Ok(serde_json::json!({
            "status": "ok",
            "payload": {
                "keyId": peer.key_id(),
                "challengeBase64": peer.peer_public_key().to_base64(),
                "signatureBase64": self.agreed_base64(peer.peer_public_key())?,
            },
        })
        .to_string()
        .into_bytes())
    }
}

#[cfg(any(test, feature = "test-support"))]
impl std::fmt::Debug for SoftwarePlatformUnlockKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SoftwarePlatformUnlockKey")
            .field("public_key", &self.public_key())
            .finish()
    }
}
