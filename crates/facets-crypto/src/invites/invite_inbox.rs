use openmls_traits::crypto::OpenMlsCrypto;
use openmls_traits::types::{HpkeAeadType, HpkeCiphertext, HpkeConfig, HpkeKdfType, HpkeKemType};
use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroize;

use crate::vault::LocalRootDerivation;
use crate::LocalRootSecret;

pub const FACETS_INVITE_INBOX_KEY_SUITE: &str = "hpke-dhkem-x25519-hkdf-sha256-aes256gcm-v1";
pub const FACETS_SEALED_INVITE_CAPSULE_SCHEMA_VERSION: u16 = 3;

const INVITE_CAPSULE_HPKE_INFO: &[u8] = b"facets-invite-capsule-hpke-v1";
const X25519_KEY_BYTES: usize = 32;

fn invite_inbox_hpke_config() -> HpkeConfig {
    HpkeConfig(
        HpkeKemType::DhKem25519,
        HpkeKdfType::HkdfSha256,
        HpkeAeadType::AesGcm256,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteInboxCryptoError {
    InvalidRequest,
    MalformedEncoding,
    WrongRecipient,
    EncryptionFailed,
    DecryptionFailed,
}

impl From<tls_codec::Error> for InviteInboxCryptoError {
    fn from(_: tls_codec::Error) -> Self {
        Self::MalformedEncoding
    }
}

impl InviteInboxCryptoError {
    fn hpke_seal_failed(_: openmls_traits::types::CryptoError) -> Self {
        Self::EncryptionFailed
    }

    fn hpke_open_failed(_: openmls_traits::types::CryptoError) -> Self {
        Self::DecryptionFailed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteCapsuleRouting {
    pub envelope_id: String,
    pub recipient_account_id: String,
    pub recipient_claim_handle: String,
    pub recipient_authority_generation: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SealInviteCapsuleRequest {
    pub routing: InviteCapsuleRouting,
    pub recipient_invite_inbox_public_key: Vec<u8>,
    pub plaintext_package_bytes: Vec<u8>,
}

impl std::fmt::Debug for SealInviteCapsuleRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SealInviteCapsuleRequest")
            .field("routing", &self.routing)
            .field(
                "recipient_invite_inbox_public_key",
                &format_args!(
                    "<public-key:{}>",
                    self.recipient_invite_inbox_public_key.len()
                ),
            )
            .field(
                "plaintext_package_bytes",
                &format_args!(
                    "<{} plaintext bytes redacted>",
                    self.plaintext_package_bytes.len()
                ),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenInviteCapsuleRequest {
    pub routing: InviteCapsuleRouting,
    pub sealed_capsule_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct InviteCapsuleAadV1 {
    schema_version: u16,
    envelope_id: VLBytes,
    recipient_account_id: VLBytes,
    recipient_claim_handle: VLBytes,
    recipient_authority_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct InviteCapsuleStoredRouting {
    envelope_id: VLBytes,
    recipient_account_id: VLBytes,
    recipient_authority_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct SealedInviteInboxCapsule {
    schema_version: u16,
    routing: InviteCapsuleStoredRouting,
    kem_output: VLBytes,
    ciphertext: VLBytes,
}

pub fn invite_inbox_public_key_bytes(local_root: &LocalRootSecret) -> Vec<u8> {
    let private_key = invite_inbox_private_key(local_root);
    PublicKey::from(&private_key).as_bytes().to_vec()
}

pub fn seal_invite_capsule(
    request: SealInviteCapsuleRequest,
) -> Result<Vec<u8>, InviteInboxCryptoError> {
    seal_to_invite_inbox(INVITE_CAPSULE_HPKE_INFO, request)
}

pub fn open_invite_capsule(
    local_root: &LocalRootSecret,
    request: OpenInviteCapsuleRequest,
) -> Result<Vec<u8>, InviteInboxCryptoError> {
    open_from_invite_inbox(INVITE_CAPSULE_HPKE_INFO, local_root, request)
}

fn seal_to_invite_inbox(
    purpose_info: &[u8],
    request: SealInviteCapsuleRequest,
) -> Result<Vec<u8>, InviteInboxCryptoError> {
    validate_routing(&request.routing)?;
    if request.plaintext_package_bytes.is_empty() {
        return Err(InviteInboxCryptoError::InvalidRequest);
    }
    public_key_from_bytes(&request.recipient_invite_inbox_public_key)?;
    let aad = aad_from_routing(request.routing);
    let aad_bytes = aad
        .tls_serialize_detached()
        .map_err(InviteInboxCryptoError::from)?;
    let sealed = openmls_rust_crypto::RustCrypto::default()
        .hpke_seal(
            invite_inbox_hpke_config(),
            &request.recipient_invite_inbox_public_key,
            purpose_info,
            &aad_bytes,
            &request.plaintext_package_bytes,
        )
        .map_err(InviteInboxCryptoError::hpke_seal_failed)?;
    SealedInviteInboxCapsule {
        schema_version: FACETS_SEALED_INVITE_CAPSULE_SCHEMA_VERSION,
        routing: InviteCapsuleStoredRouting {
            envelope_id: aad.envelope_id,
            recipient_account_id: aad.recipient_account_id,
            recipient_authority_generation: aad.recipient_authority_generation,
        },
        kem_output: sealed.kem_output,
        ciphertext: sealed.ciphertext,
    }
    .tls_serialize_detached()
    .map_err(InviteInboxCryptoError::from)
}

fn open_from_invite_inbox(
    purpose_info: &[u8],
    local_root: &LocalRootSecret,
    request: OpenInviteCapsuleRequest,
) -> Result<Vec<u8>, InviteInboxCryptoError> {
    validate_routing(&request.routing)?;
    let sealed = decode_tls_exact_bytes::<SealedInviteInboxCapsule>(&request.sealed_capsule_bytes)
        .map_err(InviteInboxCryptoError::from)?;
    if sealed.schema_version != FACETS_SEALED_INVITE_CAPSULE_SCHEMA_VERSION {
        return Err(InviteInboxCryptoError::MalformedEncoding);
    }
    let aad_bytes = capsule_aad_for(&sealed.routing, request.routing)?
        .tls_serialize_detached()
        .map_err(InviteInboxCryptoError::from)?;
    let private_key =
        zeroize::Zeroizing::new(*local_root.derive(LocalRootDerivation::InviteInboxPrivateKey));
    openmls_rust_crypto::RustCrypto::default()
        .hpke_open(
            invite_inbox_hpke_config(),
            &HpkeCiphertext {
                kem_output: sealed.kem_output,
                ciphertext: sealed.ciphertext,
            },
            private_key.as_slice(),
            purpose_info,
            &aad_bytes,
        )
        .map_err(InviteInboxCryptoError::hpke_open_failed)
}

fn capsule_aad_for(
    capsule_routing: &InviteCapsuleStoredRouting,
    routing: InviteCapsuleRouting,
) -> Result<InviteCapsuleAadV1, InviteInboxCryptoError> {
    let expected_recipient = aad_from_routing(routing);
    if capsule_routing.envelope_id != expected_recipient.envelope_id
        || capsule_routing.recipient_account_id != expected_recipient.recipient_account_id
        || capsule_routing.recipient_authority_generation == 0
        || capsule_routing.recipient_authority_generation
            > expected_recipient.recipient_authority_generation
    {
        return Err(InviteInboxCryptoError::WrongRecipient);
    }
    Ok(InviteCapsuleAadV1 {
        recipient_authority_generation: capsule_routing.recipient_authority_generation,
        ..expected_recipient
    })
}

fn invite_inbox_private_key(local_root: &LocalRootSecret) -> StaticSecret {
    let mut private_key_bytes = *local_root.derive(LocalRootDerivation::InviteInboxPrivateKey);
    let private_key = StaticSecret::from(private_key_bytes);
    private_key_bytes.zeroize();
    private_key
}

fn public_key_from_bytes(bytes: &[u8]) -> Result<PublicKey, InviteInboxCryptoError> {
    let bytes: [u8; X25519_KEY_BYTES] = bytes
        .try_into()
        .map_err(|std::array::TryFromSliceError { .. }| InviteInboxCryptoError::InvalidRequest)?;
    Ok(PublicKey::from(bytes))
}

fn aad_from_routing(routing: InviteCapsuleRouting) -> InviteCapsuleAadV1 {
    InviteCapsuleAadV1 {
        schema_version: FACETS_SEALED_INVITE_CAPSULE_SCHEMA_VERSION,
        envelope_id: routing.envelope_id.into_bytes().into(),
        recipient_account_id: routing.recipient_account_id.into_bytes().into(),
        recipient_claim_handle: routing.recipient_claim_handle.into_bytes().into(),
        recipient_authority_generation: routing.recipient_authority_generation,
    }
}

fn validate_routing(routing: &InviteCapsuleRouting) -> Result<(), InviteInboxCryptoError> {
    if routing.envelope_id.trim().is_empty()
        || routing.recipient_account_id.trim().is_empty()
        || routing.recipient_claim_handle.trim().is_empty()
        || routing.recipient_authority_generation == 0
    {
        return Err(InviteInboxCryptoError::InvalidRequest);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("root")
    }

    fn routing() -> InviteCapsuleRouting {
        InviteCapsuleRouting {
            envelope_id: "invite-a".to_string(),
            recipient_account_id: "account-bob".to_string(),
            recipient_claim_handle: "email:bob@example.com".to_string(),
            recipient_authority_generation: 3,
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn invite_inbox_public_key_is_unchanged_by_the_closed_derivation_set() {
        assert_eq!(
            hex(&invite_inbox_public_key_bytes(&root(7))),
            "281e87180dfb7339ed034564336e27e6e0caf82ea4c78fd7a228645d3ea69b18"
        );
    }

    #[test]
    fn sealed_invite_round_trips_without_plaintext() {
        let bob_root = root(7);
        let plaintext = b"Design Space / invited by Alice / claim-secret-sentinel".to_vec();
        let sealed = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: plaintext.clone(),
        })
        .expect("seal");

        assert!(!sealed
            .windows(plaintext.len())
            .any(|window| window == plaintext));
        let opened = open_invite_capsule(
            &bob_root,
            OpenInviteCapsuleRequest {
                routing: routing(),
                sealed_capsule_bytes: sealed,
            },
        )
        .expect("open");
        assert_eq!(opened, plaintext);
    }

    #[test]
    fn wrong_root_and_relabeling_fail_closed() {
        let bob_root = root(7);
        let sealed = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: b"private invite".to_vec(),
        })
        .expect("seal");

        assert_eq!(
            open_invite_capsule(
                &root(8),
                OpenInviteCapsuleRequest {
                    routing: routing(),
                    sealed_capsule_bytes: sealed.clone(),
                },
            ),
            Err(InviteInboxCryptoError::DecryptionFailed)
        );
        let mut relabeled = routing();
        relabeled.envelope_id = "invite-mallory".to_string();
        assert_eq!(
            open_invite_capsule(
                &bob_root,
                OpenInviteCapsuleRequest {
                    routing: relabeled,
                    sealed_capsule_bytes: sealed,
                },
            ),
            Err(InviteInboxCryptoError::WrongRecipient)
        );
    }

    #[test]
    fn the_sealed_capsule_binds_the_claim_handle_without_carrying_it() {
        let bob_root = root(7);
        let sealed = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: b"private invite".to_vec(),
        })
        .expect("seal");
        let handle = routing().recipient_claim_handle.into_bytes();
        assert!(!sealed.windows(handle.len()).any(|window| window == handle));
        assert!(!sealed
            .windows(b"bob@example.com".len())
            .any(|window| window == b"bob@example.com"));
        let mut other_handle = routing();
        other_handle.recipient_claim_handle = "email:mallory@example.com".to_string();
        assert_eq!(
            open_invite_capsule(
                &bob_root,
                OpenInviteCapsuleRequest {
                    routing: other_handle,
                    sealed_capsule_bytes: sealed,
                },
            ),
            Err(InviteInboxCryptoError::DecryptionFailed)
        );
    }

    #[test]
    fn seal_request_debug_redacts_plaintext_package_bytes() {
        let bob_root = root(7);
        let plaintext = b"Design Space / invited by Alice / claim-secret-sentinel".to_vec();
        let request = SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: plaintext.clone(),
        };

        let debug = format!("{request:?}");

        assert!(debug.contains("plaintext bytes redacted"));
        assert!(!debug.contains("claim-secret-sentinel"));
        assert!(!debug
            .as_bytes()
            .windows(plaintext.len())
            .any(|window| window == plaintext.as_slice()));
        assert!(debug.contains("envelope_id"));
    }

    #[test]
    fn sealed_invite_survives_a_later_recipient_authority_generation() {
        let bob_root = root(7);
        let plaintext = b"private invite".to_vec();
        let sealed = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: plaintext.clone(),
        })
        .expect("seal at generation three");

        let mut current_recipient = routing();
        current_recipient.recipient_authority_generation = 4;
        assert_eq!(
            open_invite_capsule(
                &bob_root,
                OpenInviteCapsuleRequest {
                    routing: current_recipient,
                    sealed_capsule_bytes: sealed.clone(),
                },
            ),
            Ok(plaintext)
        );

        let mut stale_recipient = routing();
        stale_recipient.recipient_authority_generation = 2;
        assert_eq!(
            open_invite_capsule(
                &bob_root,
                OpenInviteCapsuleRequest {
                    routing: stale_recipient,
                    sealed_capsule_bytes: sealed,
                },
            ),
            Err(InviteInboxCryptoError::WrongRecipient)
        );
    }

    #[test]
    fn an_invite_capsule_refuses_a_flipped_encapsulation_ciphertext_or_oversized_length() {
        let bob_root = root(7);
        let sealed = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: routing(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&bob_root),
            plaintext_package_bytes: b"private invite".to_vec(),
        })
        .expect("seal");
        let open = |bytes: Vec<u8>| {
            open_invite_capsule(
                &bob_root,
                OpenInviteCapsuleRequest {
                    routing: routing(),
                    sealed_capsule_bytes: bytes,
                },
            )
        };
        let decoded = decode_tls_exact_bytes::<SealedInviteInboxCapsule>(&sealed).expect("decodes");
        let mut flipped_enc = decoded.clone();
        let mut enc = flipped_enc.kem_output.as_slice().to_vec();
        let last = enc.len() - 1;
        enc[last] ^= 0x80;
        flipped_enc.kem_output = enc.into();
        assert_eq!(
            open(flipped_enc.tls_serialize_detached().expect("encodes")),
            Err(InviteInboxCryptoError::DecryptionFailed),
            "a malleated encapsulation, including its high bit, must not open",
        );
        let mut flipped_ciphertext = decoded;
        let mut ciphertext = flipped_ciphertext.ciphertext.as_slice().to_vec();
        ciphertext[0] ^= 1;
        flipped_ciphertext.ciphertext = ciphertext.into();
        assert_eq!(
            open(
                flipped_ciphertext
                    .tls_serialize_detached()
                    .expect("encodes")
            ),
            Err(InviteInboxCryptoError::DecryptionFailed),
        );
        let oversized = vec![
            0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
            0x00, 0x01, 0xbf, 0xff, 0xff, 0xff,
        ];
        assert_eq!(
            open(oversized),
            Err(InviteInboxCryptoError::MalformedEncoding),
            "a declared length beyond the input must be refused before any allocation",
        );
    }
}
