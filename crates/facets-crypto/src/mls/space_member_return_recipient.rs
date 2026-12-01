use openmls::prelude::{ExportSecretError, OpenMlsProvider};
use openmls_traits::crypto::OpenMlsCrypto;
use openmls_traits::types::{
    CryptoError, HpkeAeadType, HpkeCiphertext, HpkeConfig, HpkeKdfType, HpkeKemType,
};
use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use crate::mls::openmls::OpenMlsCanonicalGroupState;
use crate::mls::openmls_group_state::load_openmls_group_from_canonical_state;
use crate::EnvelopeCryptoError;

const MEMBER_RETURN_RECIPIENT_EXPORTER_LABEL: &str = "facets-space-member-return-recipient-v1";
const MEMBER_RETURN_REQUEST_HPKE_INFO: &[u8] = b"facets-space-member-return-request-v1";
const MEMBER_RETURN_RECIPIENT_SECRET_BYTES: usize = 32;
const SEALED_MEMBER_RETURN_REQUEST_SCHEMA_VERSION: u16 = 1;

fn member_return_hpke_config() -> HpkeConfig {
    HpkeConfig(
        HpkeKemType::DhKem25519,
        HpkeKdfType::HkdfSha256,
        HpkeAeadType::AesGcm256,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceMemberReturnRecipient {
    pub epoch: u64,
    pub public_key: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct SealedMemberReturnRequestV1 {
    schema_version: u16,
    epoch: u64,
    kem_output: VLBytes,
    ciphertext: VLBytes,
}

fn recipient_secret_export_failed(_: ExportSecretError) -> EnvelopeCryptoError {
    EnvelopeCryptoError::InvalidSerializedGroupState
}

fn member_return_hpke_failed(_: CryptoError) -> EnvelopeCryptoError {
    EnvelopeCryptoError::OpenMlsLifecycleFailed
}

fn sealed_member_return_request_encoding_failed(_: tls_codec::Error) -> EnvelopeCryptoError {
    EnvelopeCryptoError::InvalidPublicData
}

struct UnreadableSealedMemberReturnRequest;

impl From<tls_codec::Error> for UnreadableSealedMemberReturnRequest {
    fn from(_: tls_codec::Error) -> Self {
        Self
    }
}

impl From<UnreadableSealedMemberReturnRequest> for EnvelopeCryptoError {
    fn from(_: UnreadableSealedMemberReturnRequest) -> Self {
        Self::InvalidPublicData
    }
}

fn member_return_hpke_key_pair(
    state: &OpenMlsCanonicalGroupState,
) -> Result<(u64, openmls_traits::types::HpkeKeyPair), EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_canonical_state(state)?;
    let epoch = loaded.group().epoch().as_u64();
    if epoch == 0 || epoch != state.epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    let context = [state.scope_id.as_bytes(), &epoch.to_be_bytes()].concat();
    let ikm = zeroize::Zeroizing::new(
        loaded
            .group()
            .export_secret(
                loaded.provider().crypto(),
                MEMBER_RETURN_RECIPIENT_EXPORTER_LABEL,
                &context,
                MEMBER_RETURN_RECIPIENT_SECRET_BYTES,
            )
            .map_err(recipient_secret_export_failed)?,
    );
    let key_pair = loaded
        .provider()
        .crypto()
        .derive_hpke_keypair(member_return_hpke_config(), &ikm)
        .map_err(member_return_hpke_failed)?;
    Ok((epoch, key_pair))
}

pub fn space_member_return_recipient_from_canonical_state(
    state: &OpenMlsCanonicalGroupState,
) -> Result<SpaceMemberReturnRecipient, EnvelopeCryptoError> {
    let (epoch, key_pair) = member_return_hpke_key_pair(state)?;
    Ok(SpaceMemberReturnRecipient {
        epoch,
        public_key: key_pair.public,
    })
}

fn member_return_request_info(space_id: &str, epoch: u64, request_id: &str) -> Vec<u8> {
    [
        MEMBER_RETURN_REQUEST_HPKE_INFO,
        space_id.as_bytes(),
        &epoch.to_be_bytes(),
        request_id.as_bytes(),
    ]
    .iter()
    .flat_map(|field| {
        (field.len() as u64)
            .to_be_bytes()
            .into_iter()
            .chain(field.iter().copied())
    })
    .collect()
}

pub fn seal_member_return_request(
    recipient: &SpaceMemberReturnRecipient,
    space_id: &str,
    request_id: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    if recipient.epoch == 0
        || recipient.public_key.is_empty()
        || space_id.trim().is_empty()
        || request_id.trim().is_empty()
        || plaintext.is_empty()
    {
        return Err(EnvelopeCryptoError::InvalidPublicData);
    }
    let sealed = openmls_rust_crypto::RustCrypto::default()
        .hpke_seal(
            member_return_hpke_config(),
            &recipient.public_key,
            &member_return_request_info(space_id, recipient.epoch, request_id),
            &[],
            plaintext,
        )
        .map_err(member_return_hpke_failed)?;
    SealedMemberReturnRequestV1 {
        schema_version: SEALED_MEMBER_RETURN_REQUEST_SCHEMA_VERSION,
        epoch: recipient.epoch,
        kem_output: sealed.kem_output,
        ciphertext: sealed.ciphertext,
    }
    .tls_serialize_detached()
    .map_err(sealed_member_return_request_encoding_failed)
}

fn decode_sealed_member_return_request(
    sealed: &[u8],
) -> Result<SealedMemberReturnRequestV1, UnreadableSealedMemberReturnRequest> {
    let decoded = decode_tls_exact_bytes::<SealedMemberReturnRequestV1>(sealed)?;
    if decoded.schema_version != SEALED_MEMBER_RETURN_REQUEST_SCHEMA_VERSION || decoded.epoch == 0 {
        return Err(UnreadableSealedMemberReturnRequest);
    }
    Ok(decoded)
}

pub fn sealed_member_return_request_epoch(sealed: &[u8]) -> Option<u64> {
    match decode_sealed_member_return_request(sealed) {
        Ok(decoded) => Some(decoded.epoch),
        Err(UnreadableSealedMemberReturnRequest) => None,
    }
}

pub fn open_member_return_request(
    state_at_sealed_epoch: &OpenMlsCanonicalGroupState,
    space_id: &str,
    request_id: &str,
    sealed: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let decoded = decode_sealed_member_return_request(sealed)?;
    if decoded.epoch != state_at_sealed_epoch.epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    let (epoch, key_pair) = member_return_hpke_key_pair(state_at_sealed_epoch)?;
    openmls_rust_crypto::RustCrypto::default()
        .hpke_open(
            member_return_hpke_config(),
            &HpkeCiphertext {
                kem_output: decoded.kem_output,
                ciphertext: decoded.ciphertext,
            },
            key_pair.private.as_ref(),
            &member_return_request_info(space_id, epoch, request_id),
            &[],
        )
        .map_err(member_return_hpke_failed)
}
