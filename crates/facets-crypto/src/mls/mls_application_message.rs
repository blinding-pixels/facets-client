use std::fmt;

use crate::digest::sha256;
use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use crate::{
    sign_openmls_device_authority, verify_openmls_device_authority, EnvelopeHeadAttestation,
    EnvelopeKind, OpenMlsDeviceSigningKeyPair, MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES,
    MAX_HEAD_ATTESTATION_ENTRIES, MAX_SYNC_LOCATOR_ID_BYTES, U64_MAX_DECIMAL_DIGITS,
};

pub const FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION: u16 = 1;
pub const FACETS_MLS_APPLICATION_MESSAGE_CANONICALIZATION_ID: &str =
    "facets.mls-application-message.tls.v1";
pub const FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE: &str = "facets.sync.application.v1";
pub const FACETS_SYNC_MLS_APPLICATION_PAYLOAD_SCHEMA_VERSION: u16 = 1;

const MAX_SYNC_MESSAGE_ID_BYTES: usize =
    2 * MAX_SYNC_LOCATOR_ID_BYTES + 2 * U64_MAX_DECIMAL_DIGITS + 3;
const MAX_HEAD_ATTESTATION_JSON_BYTES: usize = r#"{"highest_seen":{},"contiguous_frontier":{}}"#
    .len()
    + 2 * MAX_HEAD_ATTESTATION_ENTRIES
        * ("\\u0001".len() * MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES
            + 2
            + 1
            + U64_MAX_DECIMAL_DIGITS
            + 1);
const MLS_SYNC_APPLICATION_MAX_WRAPPER_BYTES: usize = 2
    + (2 + 64)
    + 2
    + (1 + FACETS_MLS_APPLICATION_MESSAGE_CANONICALIZATION_ID.len())
    + (1 + FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE.len())
    + 4 * (2 + MAX_SYNC_LOCATOR_ID_BYTES)
    + (2 + MAX_SYNC_MESSAGE_ID_BYTES)
    + 8
    + (1 + 32)
    + 4
    + 2
    + (2 + MAX_SYNC_LOCATOR_ID_BYTES)
    + 8
    + 8
    + 1
    + (2 + MAX_SYNC_LOCATOR_ID_BYTES)
    + 8
    + 4
    + 4;
pub const MAX_MLS_SYNC_APPLICATION_SEAL_OVERHEAD_BYTES: usize =
    super::openmls::OPENMLS_APPLICATION_MESSAGE_MAX_FRAMING_BYTES
        + MLS_SYNC_APPLICATION_MAX_WRAPPER_BYTES
        + MAX_HEAD_ATTESTATION_JSON_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlsApplicationMessageError {
    MalformedEncoding,
    UnsupportedVersion,
    UnsupportedCanonicalization,
    EmptyField,
    PayloadHashMismatch,
    SyncHeadAttestationEncodingEof,
    SyncHeadAttestationEncodingData,
    SyncHeadAttestationEncodingSyntax,
    SyncHeadAttestationEncodingIo,
    SyncPayloadEncoding(crate::TlsCodecFailure),
    VerifiedSyncPayloadDecoding(crate::TlsCodecFailure),
    SyncHeadAttestationDecodingEof,
    SyncHeadAttestationDecodingData,
    SyncHeadAttestationDecodingSyntax,
    SyncHeadAttestationDecodingIo,
    VerifiedSyncHeadAttestationValidation(crate::EnvelopeCryptoError),
    UnverifiedMessageDecoding(crate::TlsCodecFailure),
    UnverifiedSyncPayloadDecoding(crate::TlsCodecFailure),
    IssueSyncHeadAttestationValidation(crate::EnvelopeCryptoError),
    ApplicationSigning(crate::EnvelopeCryptoError),
    ApplicationEncoding(crate::TlsCodecFailure),
    RoutingMessageDecoding(crate::TlsCodecFailure),
    VerifiedMessageDecoding(crate::TlsCodecFailure),
    ApplicationVerification(crate::EnvelopeCryptoError),
    ApplicationPayloadEncoding(crate::TlsCodecFailure),
    Utf8Incomplete,
    Utf8Invalid,
}

#[derive(Clone, PartialEq, Eq)]
pub struct MlsApplicationMessageIssueRequest {
    pub message_type: String,
    pub space_id: String,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub message_id: String,
    pub issued_at_unix_ms: u64,
    pub payload_bytes: Vec<u8>,
}

impl fmt::Debug for MlsApplicationMessageIssueRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlsApplicationMessageIssueRequest")
            .field("message_type", &self.message_type)
            .field("space_id", &self.space_id)
            .field("sender_account_id", &self.sender_account_id)
            .field("sender_device_id", &self.sender_device_id)
            .field("sender_participant_id", &self.sender_participant_id)
            .field("message_id", &self.message_id)
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field(
                "payload_bytes",
                &format_args!("<redacted:{}>", self.payload_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct UnverifiedMlsApplicationMessageRoutingFields {
    pub message_type: String,
    pub space_id: String,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub message_id: String,
}

impl fmt::Debug for UnverifiedMlsApplicationMessageRoutingFields {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UnverifiedMlsApplicationMessageRoutingFields")
            .field("message_type", &self.message_type)
            .field("space_id", &self.space_id)
            .field("sender_account_id", &"<redacted>")
            .field("sender_device_id", &"<redacted>")
            .field("sender_participant_id", &"<redacted>")
            .field("message_id", &self.message_id)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedMlsApplicationMessage {
    pub message_type: String,
    pub space_id: String,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub message_id: String,
    pub issued_at_unix_ms: u64,
    pub payload_sha256: Vec<u8>,
    pub payload_bytes: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct MlsSyncApplicationPayloadIssueRequest {
    pub space_id: String,
    pub stream_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub kind: EnvelopeKind,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub issued_at_unix_ms: u64,
    pub payload_bytes: Vec<u8>,
    pub head_attestation: Option<EnvelopeHeadAttestation>,
}

impl fmt::Debug for MlsSyncApplicationPayloadIssueRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlsSyncApplicationPayloadIssueRequest")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("sequence", &self.sequence)
            .field("kind", &self.kind)
            .field("authority_frontier_id", &self.authority_frontier_id)
            .field("frontier_epoch", &self.frontier_epoch)
            .field("sender_account_id", &"<redacted>")
            .field("sender_device_id", &"<redacted>")
            .field("sender_participant_id", &"<redacted>")
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field(
                "payload_bytes",
                &format_args!("<redacted:{}>", self.payload_bytes.len()),
            )
            .field("head_attestation", &self.head_attestation)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedMlsSyncApplicationPayload {
    pub space_id: String,
    pub stream_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub kind: EnvelopeKind,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub issued_at_unix_ms: u64,
    pub payload_bytes: Vec<u8>,
    pub head_attestation: Option<EnvelopeHeadAttestation>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct UnverifiedMlsSyncApplicationPayload {
    pub space_id: String,
    pub stream_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub kind: EnvelopeKind,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub sender_account_id: String,
    pub sender_device_id: String,
    pub sender_participant_id: String,
    pub payload_bytes: Vec<u8>,
}

impl fmt::Debug for UnverifiedMlsSyncApplicationPayload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UnverifiedMlsSyncApplicationPayload")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("sequence", &self.sequence)
            .field("kind", &self.kind)
            .field("authority_frontier_id", &self.authority_frontier_id)
            .field("frontier_epoch", &self.frontier_epoch)
            .field("sender_account_id", &"<redacted>")
            .field("sender_device_id", &"<redacted>")
            .field("sender_participant_id", &"<redacted>")
            .field(
                "payload_bytes",
                &format_args!("<redacted:{}>", self.payload_bytes.len()),
            )
            .finish()
    }
}

impl fmt::Debug for VerifiedMlsSyncApplicationPayload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedMlsSyncApplicationPayload")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("sequence", &self.sequence)
            .field("kind", &self.kind)
            .field("authority_frontier_id", &self.authority_frontier_id)
            .field("frontier_epoch", &self.frontier_epoch)
            .field("sender_account_id", &"<redacted>")
            .field("sender_device_id", &"<redacted>")
            .field("sender_participant_id", &"<redacted>")
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field(
                "payload_bytes",
                &format_args!("<redacted:{}>", self.payload_bytes.len()),
            )
            .field("head_attestation", &self.head_attestation)
            .finish()
    }
}

impl fmt::Debug for VerifiedMlsApplicationMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedMlsApplicationMessage")
            .field("message_type", &self.message_type)
            .field("space_id", &self.space_id)
            .field("sender_account_id", &"<redacted>")
            .field("sender_device_id", &"<redacted>")
            .field("sender_participant_id", &"<redacted>")
            .field("message_id", &self.message_id)
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field(
                "payload_sha256",
                &format_args!("<sha256:{}>", self.payload_sha256.len()),
            )
            .field(
                "payload_bytes",
                &format_args!("<redacted:{}>", self.payload_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct MlsApplicationMessagePayloadV1 {
    schema_version: u16,
    canonicalization_id: VLBytes,
    message_type: VLBytes,
    space_id: VLBytes,
    sender_account_id: VLBytes,
    sender_device_id: VLBytes,
    sender_participant_id: VLBytes,
    message_id: VLBytes,
    issued_at_unix_ms: u64,
    payload_sha256: VLBytes,
    payload_bytes: VLBytes,
}

#[derive(Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct MlsApplicationMessageV1 {
    schema_version: u16,
    payload: MlsApplicationMessagePayloadV1,
    device_signature: VLBytes,
}

#[derive(Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct MlsSyncApplicationPayloadV1 {
    schema_version: u16,
    stream_id: VLBytes,
    epoch: u64,
    sequence: u64,
    kind: u8,
    authority_frontier_id: VLBytes,
    frontier_epoch: u64,
    head_attestation_json: VLBytes,
    payload_bytes: VLBytes,
}

pub fn issue_mls_sync_application_payload(
    signer: &OpenMlsDeviceSigningKeyPair,
    request: MlsSyncApplicationPayloadIssueRequest,
) -> Result<Vec<u8>, MlsApplicationMessageError> {
    validate_sync_payload_issue_request(&request)?;
    let message_id = format!(
        "{}:{}:{}:{}",
        request.space_id, request.stream_id, request.epoch, request.sequence
    );
    let payload = MlsSyncApplicationPayloadV1 {
        schema_version: FACETS_SYNC_MLS_APPLICATION_PAYLOAD_SCHEMA_VERSION,
        stream_id: request.stream_id.into_bytes().into(),
        epoch: request.epoch,
        sequence: request.sequence,
        kind: encode_envelope_kind(request.kind),
        authority_frontier_id: request.authority_frontier_id.into_bytes().into(),
        frontier_epoch: request.frontier_epoch,
        head_attestation_json: request
            .head_attestation
            .as_ref()
            .map(serde_json::to_vec)
            .transpose()
            .map_err(|error| match error.classify() {
                serde_json::error::Category::Io => {
                    MlsApplicationMessageError::SyncHeadAttestationEncodingIo
                }
                serde_json::error::Category::Syntax => {
                    MlsApplicationMessageError::SyncHeadAttestationEncodingSyntax
                }
                serde_json::error::Category::Data => {
                    MlsApplicationMessageError::SyncHeadAttestationEncodingData
                }
                serde_json::error::Category::Eof => {
                    MlsApplicationMessageError::SyncHeadAttestationEncodingEof
                }
            })?
            .unwrap_or_default()
            .into(),
        payload_bytes: request.payload_bytes.into(),
    };
    let payload_bytes = payload
        .tls_serialize_detached()
        .map_err(|error| MlsApplicationMessageError::SyncPayloadEncoding(error.into()))?;
    issue_mls_application_message(
        signer,
        MlsApplicationMessageIssueRequest {
            message_type: FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE.to_string(),
            space_id: request.space_id,
            sender_account_id: request.sender_account_id,
            sender_device_id: request.sender_device_id,
            sender_participant_id: request.sender_participant_id,
            message_id,
            issued_at_unix_ms: request.issued_at_unix_ms,
            payload_bytes,
        },
    )
}

pub fn verify_mls_sync_application_payload(
    signed_payload_bytes: &[u8],
    expected_device_signing_public_key: &[u8],
) -> Result<VerifiedMlsSyncApplicationPayload, MlsApplicationMessageError> {
    let verified =
        verify_mls_application_message(signed_payload_bytes, expected_device_signing_public_key)?;
    if verified.message_type != FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE {
        return Err(MlsApplicationMessageError::UnsupportedCanonicalization);
    }
    let payload = decode_tls_exact_bytes::<MlsSyncApplicationPayloadV1>(&verified.payload_bytes)
        .map_err(|error| MlsApplicationMessageError::VerifiedSyncPayloadDecoding(error.into()))?;
    validate_sync_payload_shape(&payload)?;
    let head_attestation = if payload.head_attestation_json.as_slice().is_empty() {
        None
    } else {
        let attestation = serde_json::from_slice::<EnvelopeHeadAttestation>(
            payload.head_attestation_json.as_slice(),
        )
        .map_err(|error| match error.classify() {
            serde_json::error::Category::Io => {
                MlsApplicationMessageError::SyncHeadAttestationDecodingIo
            }
            serde_json::error::Category::Syntax => {
                MlsApplicationMessageError::SyncHeadAttestationDecodingSyntax
            }
            serde_json::error::Category::Data => {
                MlsApplicationMessageError::SyncHeadAttestationDecodingData
            }
            serde_json::error::Category::Eof => {
                MlsApplicationMessageError::SyncHeadAttestationDecodingEof
            }
        })?;
        attestation
            .validate()
            .map_err(MlsApplicationMessageError::VerifiedSyncHeadAttestationValidation)?;
        Some(attestation)
    };
    Ok(VerifiedMlsSyncApplicationPayload {
        space_id: verified.space_id,
        stream_id: bytes_to_string(payload.stream_id.as_slice())?,
        epoch: payload.epoch,
        sequence: payload.sequence,
        kind: decode_envelope_kind(payload.kind)?,
        authority_frontier_id: bytes_to_string(payload.authority_frontier_id.as_slice())?,
        frontier_epoch: payload.frontier_epoch,
        sender_account_id: verified.sender_account_id,
        sender_device_id: verified.sender_device_id,
        sender_participant_id: verified.sender_participant_id,
        issued_at_unix_ms: verified.issued_at_unix_ms,
        payload_bytes: payload.payload_bytes.as_slice().to_vec(),
        head_attestation,
    })
}

pub fn unverified_mls_sync_application_payload(
    signed_payload_bytes: &[u8],
) -> Result<UnverifiedMlsSyncApplicationPayload, MlsApplicationMessageError> {
    ensure_message_version_prefix(signed_payload_bytes)?;
    let message = decode_tls_exact_bytes::<MlsApplicationMessageV1>(signed_payload_bytes)
        .map_err(|error| MlsApplicationMessageError::UnverifiedMessageDecoding(error.into()))?;
    validate_payload_shape(&message.payload)?;
    if message.payload.message_type.as_slice()
        != FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE.as_bytes()
    {
        return Err(MlsApplicationMessageError::UnsupportedCanonicalization);
    }
    let payload = decode_tls_exact_bytes::<MlsSyncApplicationPayloadV1>(
        message.payload.payload_bytes.as_slice(),
    )
    .map_err(|error| MlsApplicationMessageError::UnverifiedSyncPayloadDecoding(error.into()))?;
    validate_sync_payload_shape(&payload)?;
    Ok(UnverifiedMlsSyncApplicationPayload {
        space_id: bytes_to_string(message.payload.space_id.as_slice())?,
        stream_id: bytes_to_string(payload.stream_id.as_slice())?,
        epoch: payload.epoch,
        sequence: payload.sequence,
        kind: decode_envelope_kind(payload.kind)?,
        authority_frontier_id: bytes_to_string(payload.authority_frontier_id.as_slice())?,
        frontier_epoch: payload.frontier_epoch,
        sender_account_id: bytes_to_string(message.payload.sender_account_id.as_slice())?,
        sender_device_id: bytes_to_string(message.payload.sender_device_id.as_slice())?,
        sender_participant_id: bytes_to_string(message.payload.sender_participant_id.as_slice())?,
        payload_bytes: payload.payload_bytes.as_slice().to_vec(),
    })
}

fn validate_sync_payload_shape(
    payload: &MlsSyncApplicationPayloadV1,
) -> Result<(), MlsApplicationMessageError> {
    if payload.schema_version != FACETS_SYNC_MLS_APPLICATION_PAYLOAD_SCHEMA_VERSION
        || payload.stream_id.as_slice().is_empty()
        || payload.epoch == 0
        || payload.sequence == 0
        || payload.authority_frontier_id.as_slice().is_empty()
        || payload.frontier_epoch == 0
        || payload.payload_bytes.as_slice().is_empty()
    {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    Ok(())
}

fn validate_sync_payload_issue_request(
    request: &MlsSyncApplicationPayloadIssueRequest,
) -> Result<(), MlsApplicationMessageError> {
    if request.space_id.trim().is_empty()
        || request.stream_id.trim().is_empty()
        || request.epoch == 0
        || request.sequence == 0
        || request.authority_frontier_id.trim().is_empty()
        || request.frontier_epoch == 0
        || request.sender_account_id.trim().is_empty()
        || request.sender_device_id.trim().is_empty()
        || request.sender_participant_id.trim().is_empty()
        || request.issued_at_unix_ms == 0
        || request.payload_bytes.is_empty()
    {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    if [
        &request.space_id,
        &request.stream_id,
        &request.authority_frontier_id,
        &request.sender_account_id,
        &request.sender_device_id,
        &request.sender_participant_id,
    ]
    .into_iter()
    .any(|value| value.len() > MAX_SYNC_LOCATOR_ID_BYTES)
    {
        return Err(MlsApplicationMessageError::MalformedEncoding);
    }
    if let Some(attestation) = &request.head_attestation {
        attestation
            .validate()
            .map_err(MlsApplicationMessageError::IssueSyncHeadAttestationValidation)?;
    }
    Ok(())
}

fn encode_envelope_kind(kind: EnvelopeKind) -> u8 {
    match kind {
        EnvelopeKind::Snapshot => 1,
        EnvelopeKind::Update => 2,
        EnvelopeKind::Control => 3,
    }
}

fn decode_envelope_kind(kind: u8) -> Result<EnvelopeKind, MlsApplicationMessageError> {
    match kind {
        1 => Ok(EnvelopeKind::Snapshot),
        2 => Ok(EnvelopeKind::Update),
        3 => Ok(EnvelopeKind::Control),
        _ => Err(MlsApplicationMessageError::MalformedEncoding),
    }
}

pub fn issue_mls_application_message(
    signer: &OpenMlsDeviceSigningKeyPair,
    request: MlsApplicationMessageIssueRequest,
) -> Result<Vec<u8>, MlsApplicationMessageError> {
    validate_issue_request(&request)?;
    let payload = MlsApplicationMessagePayloadV1 {
        schema_version: FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION,
        canonicalization_id: FACETS_MLS_APPLICATION_MESSAGE_CANONICALIZATION_ID
            .as_bytes()
            .to_vec()
            .into(),
        message_type: request.message_type.into_bytes().into(),
        space_id: request.space_id.into_bytes().into(),
        sender_account_id: request.sender_account_id.into_bytes().into(),
        sender_device_id: request.sender_device_id.into_bytes().into(),
        sender_participant_id: request.sender_participant_id.into_bytes().into(),
        message_id: request.message_id.into_bytes().into(),
        issued_at_unix_ms: request.issued_at_unix_ms,
        payload_sha256: sha256(&request.payload_bytes).to_vec().into(),
        payload_bytes: request.payload_bytes.into(),
    };
    let payload_bytes = payload_bytes(&payload)?;
    let device_signature = sign_openmls_device_authority(signer, &payload_bytes)
        .map_err(MlsApplicationMessageError::ApplicationSigning)?;
    MlsApplicationMessageV1 {
        schema_version: FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION,
        payload,
        device_signature: device_signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| MlsApplicationMessageError::ApplicationEncoding(error.into()))
}

pub fn unverified_routing_fields_from_mls_application_message(
    message_bytes: &[u8],
) -> Result<UnverifiedMlsApplicationMessageRoutingFields, MlsApplicationMessageError> {
    ensure_message_version_prefix(message_bytes)?;
    let message = decode_tls_exact_bytes::<MlsApplicationMessageV1>(message_bytes)
        .map_err(|error| MlsApplicationMessageError::RoutingMessageDecoding(error.into()))?;
    validate_payload_shape(&message.payload)?;
    Ok(UnverifiedMlsApplicationMessageRoutingFields {
        message_type: bytes_to_string(message.payload.message_type.as_slice())?,
        space_id: bytes_to_string(message.payload.space_id.as_slice())?,
        sender_account_id: bytes_to_string(message.payload.sender_account_id.as_slice())?,
        sender_device_id: bytes_to_string(message.payload.sender_device_id.as_slice())?,
        sender_participant_id: bytes_to_string(message.payload.sender_participant_id.as_slice())?,
        message_id: bytes_to_string(message.payload.message_id.as_slice())?,
    })
}

pub fn verify_mls_application_message(
    message_bytes: &[u8],
    expected_device_signing_public_key: &[u8],
) -> Result<VerifiedMlsApplicationMessage, MlsApplicationMessageError> {
    if expected_device_signing_public_key.is_empty() {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    ensure_message_version_prefix(message_bytes)?;
    let message = decode_tls_exact_bytes::<MlsApplicationMessageV1>(message_bytes)
        .map_err(|error| MlsApplicationMessageError::VerifiedMessageDecoding(error.into()))?;
    validate_payload_shape(&message.payload)?;
    if message.device_signature.as_slice().is_empty() {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    let payload_bytes = payload_bytes(&message.payload)?;
    verify_openmls_device_authority(
        expected_device_signing_public_key,
        &payload_bytes,
        message.device_signature.as_slice(),
    )
    .map_err(MlsApplicationMessageError::ApplicationVerification)?;
    let payload_bytes = message.payload.payload_bytes.as_slice().to_vec();
    let payload_sha256 = message.payload.payload_sha256.as_slice().to_vec();
    if payload_sha256 != sha256(&payload_bytes) {
        return Err(MlsApplicationMessageError::PayloadHashMismatch);
    }
    Ok(VerifiedMlsApplicationMessage {
        message_type: bytes_to_string(message.payload.message_type.as_slice())?,
        space_id: bytes_to_string(message.payload.space_id.as_slice())?,
        sender_account_id: bytes_to_string(message.payload.sender_account_id.as_slice())?,
        sender_device_id: bytes_to_string(message.payload.sender_device_id.as_slice())?,
        sender_participant_id: bytes_to_string(message.payload.sender_participant_id.as_slice())?,
        message_id: bytes_to_string(message.payload.message_id.as_slice())?,
        issued_at_unix_ms: message.payload.issued_at_unix_ms,
        payload_sha256,
        payload_bytes,
    })
}

fn validate_issue_request(
    request: &MlsApplicationMessageIssueRequest,
) -> Result<(), MlsApplicationMessageError> {
    if request.message_type.trim().is_empty()
        || request.space_id.trim().is_empty()
        || request.sender_account_id.trim().is_empty()
        || request.sender_device_id.trim().is_empty()
        || request.sender_participant_id.trim().is_empty()
        || request.message_id.trim().is_empty()
        || request.issued_at_unix_ms == 0
        || request.payload_bytes.is_empty()
    {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    Ok(())
}

fn validate_payload_shape(
    payload: &MlsApplicationMessagePayloadV1,
) -> Result<(), MlsApplicationMessageError> {
    if payload.schema_version != FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION {
        return Err(MlsApplicationMessageError::UnsupportedVersion);
    }
    if payload.canonicalization_id.as_slice()
        != FACETS_MLS_APPLICATION_MESSAGE_CANONICALIZATION_ID.as_bytes()
    {
        return Err(MlsApplicationMessageError::UnsupportedCanonicalization);
    }
    if payload.message_type.as_slice().is_empty()
        || payload.space_id.as_slice().is_empty()
        || payload.sender_account_id.as_slice().is_empty()
        || payload.sender_device_id.as_slice().is_empty()
        || payload.sender_participant_id.as_slice().is_empty()
        || payload.message_id.as_slice().is_empty()
        || payload.issued_at_unix_ms == 0
        || payload.payload_sha256.as_slice().len() != 32
        || payload.payload_bytes.as_slice().is_empty()
    {
        return Err(MlsApplicationMessageError::EmptyField);
    }
    Ok(())
}

fn payload_bytes(
    payload: &MlsApplicationMessagePayloadV1,
) -> Result<Vec<u8>, MlsApplicationMessageError> {
    payload
        .tls_serialize_detached()
        .map_err(|error| MlsApplicationMessageError::ApplicationPayloadEncoding(error.into()))
}

fn ensure_message_version_prefix(bytes: &[u8]) -> Result<(), MlsApplicationMessageError> {
    if bytes.len() < 2 {
        return Err(MlsApplicationMessageError::MalformedEncoding);
    }
    if u16::from_be_bytes([bytes[0], bytes[1]]) != FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION {
        return Err(MlsApplicationMessageError::UnsupportedVersion);
    }
    Ok(())
}

fn bytes_to_string(bytes: &[u8]) -> Result<String, MlsApplicationMessageError> {
    String::from_utf8(bytes.to_vec()).map_err(|error| match error.utf8_error().error_len() {
        Some(_) => MlsApplicationMessageError::Utf8Invalid,
        None => MlsApplicationMessageError::Utf8Incomplete,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_openmls_device_signing_key_pair;

    #[test]
    fn mls_application_message_signature_covers_routing_and_payload_fields() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer should generate");
        let message = issue_mls_application_message(
            &signer,
            MlsApplicationMessageIssueRequest {
                message_type: "facets.application-message.test.v1".to_string(),
                space_id: "space-a".to_string(),
                sender_account_id: "account-a".to_string(),
                sender_device_id: "device-a".to_string(),
                sender_participant_id: "participant-a".to_string(),
                message_id: "message-a".to_string(),
                issued_at_unix_ms: 1_700_000_000_000,
                payload_bytes: b"payload-a".to_vec(),
            },
        )
        .expect("message should issue");
        let verified = verify_mls_application_message(&message, signer.public_key())
            .expect("message should verify");
        assert_eq!(verified.payload_bytes, b"payload-a");

        for tamper in [
            TamperField::MessageType,
            TamperField::SpaceId,
            TamperField::SenderAccountId,
            TamperField::SenderDeviceId,
            TamperField::SenderParticipantId,
            TamperField::MessageId,
            TamperField::PayloadHash,
            TamperField::PayloadBytes,
        ] {
            let mut decoded = decode_tls_exact_bytes::<MlsApplicationMessageV1>(&message)
                .expect("message should decode");
            match tamper {
                TamperField::MessageType => decoded.payload.message_type = b"other".to_vec().into(),
                TamperField::SpaceId => decoded.payload.space_id = b"space-b".to_vec().into(),
                TamperField::SenderAccountId => {
                    decoded.payload.sender_account_id = b"account-b".to_vec().into()
                }
                TamperField::SenderDeviceId => {
                    decoded.payload.sender_device_id = b"device-b".to_vec().into()
                }
                TamperField::SenderParticipantId => {
                    decoded.payload.sender_participant_id = b"participant-b".to_vec().into()
                }
                TamperField::MessageId => decoded.payload.message_id = b"message-b".to_vec().into(),
                TamperField::PayloadHash => decoded.payload.payload_sha256 = vec![9; 32].into(),
                TamperField::PayloadBytes => {
                    decoded.payload.payload_bytes = b"payload-b".to_vec().into()
                }
            }
            let tampered = decoded
                .tls_serialize_detached()
                .expect("tampered message should serialize");
            let error = verify_mls_application_message(&tampered, signer.public_key())
                .expect_err("tampered signed field must fail");
            assert_eq!(
                error,
                MlsApplicationMessageError::ApplicationVerification(
                    crate::EnvelopeCryptoError::MlsSignatureMismatch(
                        crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(
                            crate::mls::openmls_diagnostic_codes::OpenMlsCryptoFailure::InvalidSignature,
                        ),
                    ),
                ),
                "tamper {tamper:?} should fail through the signature verification step"
            );
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum TamperField {
        MessageType,
        SpaceId,
        SenderAccountId,
        SenderDeviceId,
        SenderParticipantId,
        MessageId,
        PayloadHash,
        PayloadBytes,
    }
}
