use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use crate::digest::sha256_hex;
use crate::{
    invite_package_sha256_hex, sign_openmls_device_authority, verify_device_identity_certificate,
    verify_openmls_device_authority, FacetsMlsCertificateError, InviteEnvelopeLifecycleState,
    OpenMlsDeviceSigningKeyPair,
};

pub const FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION: u16 = 3;
pub const FACETS_PENDING_INVITE_EXPIRY_MS: u64 = 30 * 24 * 60 * 60 * 1000;
pub const FACETS_INVITE_CLAIM_SECRET_COMMITMENT_SUITE: &str = "sha256-hex";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedInviteEnvelopeError {
    MalformedEncoding,
    UnsupportedVersion,
    EmptyField,
    InvalidCommitment,
    InvalidLifetime,
    Expired,
    DeviceCertificateRejected,
    DeviceCertificatePayloadMismatch,
    SignatureInvalid,
    Consumed,
    Revoked,
    WrongClaimSecretPreimage,
    IssueSignature(crate::EnvelopeCryptoError),
    IssueWire(crate::TlsCodecFailure),
    VerifyWire(crate::TlsCodecFailure),
    EnvelopeDeviceCertificate(FacetsMlsCertificateError),
    VerifySignature(crate::EnvelopeCryptoError),
    RoutingWire(crate::TlsCodecFailure),
    PayloadWire(crate::TlsCodecFailure),
    FieldUtf8Invalid,
    FieldUtf8Incomplete,
    WithdrawalIssueSignature(crate::EnvelopeCryptoError),
    WithdrawalIssueWire(crate::TlsCodecFailure),
    WithdrawalVerifyWire(crate::TlsCodecFailure),
    WithdrawalDeviceCertificate(FacetsMlsCertificateError),
    WithdrawalVerifySignature(crate::EnvelopeCryptoError),
}

impl SignedInviteEnvelopeError {
    pub fn signed_invite_envelope_public_error(&self) -> Self {
        match self {
            Self::MalformedEncoding => Self::MalformedEncoding,
            Self::UnsupportedVersion => Self::UnsupportedVersion,
            Self::EmptyField => Self::EmptyField,
            Self::InvalidCommitment => Self::InvalidCommitment,
            Self::InvalidLifetime => Self::InvalidLifetime,
            Self::Expired => Self::Expired,
            Self::DeviceCertificateRejected => Self::DeviceCertificateRejected,
            Self::DeviceCertificatePayloadMismatch => Self::DeviceCertificatePayloadMismatch,
            Self::SignatureInvalid => Self::SignatureInvalid,
            Self::Consumed => Self::Consumed,
            Self::Revoked => Self::Revoked,
            Self::WrongClaimSecretPreimage => Self::WrongClaimSecretPreimage,
            Self::IssueSignature(..) => Self::SignatureInvalid,
            Self::IssueWire(_) => Self::MalformedEncoding,
            Self::VerifyWire(_) => Self::MalformedEncoding,
            Self::EnvelopeDeviceCertificate(..) => Self::DeviceCertificateRejected,
            Self::VerifySignature(..) => Self::SignatureInvalid,
            Self::RoutingWire(_) => Self::MalformedEncoding,
            Self::PayloadWire(_) => Self::MalformedEncoding,
            Self::FieldUtf8Invalid => Self::MalformedEncoding,
            Self::FieldUtf8Incomplete => Self::MalformedEncoding,
            Self::WithdrawalIssueSignature(..) => Self::SignatureInvalid,
            Self::WithdrawalIssueWire(_) => Self::MalformedEncoding,
            Self::WithdrawalVerifyWire(_) => Self::MalformedEncoding,
            Self::WithdrawalDeviceCertificate(..) => Self::DeviceCertificateRejected,
            Self::WithdrawalVerifySignature(..) => Self::SignatureInvalid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedInviteEnvelopeIssueRequest {
    pub envelope_id: String,
    pub space_id: String,
    pub space_display_name: String,
    pub inviter_display_name: Option<String>,
    pub role: String,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub recipient_claim_handle: String,
    pub issued_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub inviter_account_id: String,
    pub inviter_participant_id: String,
    pub inviter_device_id: String,
    pub inviter_device_binding_id: String,
    pub nonce: Vec<u8>,
    pub claim_secret_commitment_sha256: String,
    pub device_identity_certificate_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedInviteEnvelopeValidationContext {
    pub pinned_account_binding_public_key: Vec<u8>,
    pub current_authority_generation: u64,
    pub now_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSignedInviteEnvelope {
    pub envelope_id: String,
    pub space_id: String,
    pub space_display_name: String,
    pub inviter_display_name: Option<String>,
    pub role: String,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub recipient_claim_handle: String,
    pub issued_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub inviter_account_id: String,
    pub inviter_participant_id: String,
    pub inviter_device_id: String,
    pub inviter_device_binding_id: String,
    pub nonce: Vec<u8>,
    pub claim_secret_commitment_sha256: String,
    pub device_identity_certificate_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedSignedInviteEnvelopeRoutingFields {
    pub envelope_id: String,
    pub space_id: String,
    pub space_display_name: String,
    pub inviter_display_name: Option<String>,
    pub role: String,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub recipient_claim_handle: String,
    pub issued_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub inviter_account_id: String,
    pub inviter_participant_id: String,
    pub inviter_device_id: String,
    pub inviter_device_binding_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct SignedInviteEnvelopePayloadV3 {
    schema_version: u16,
    envelope_id: VLBytes,
    space_id: VLBytes,
    space_display_name: VLBytes,
    inviter_display_name_present: u8,
    inviter_display_name: VLBytes,
    role: VLBytes,
    accepted_epoch: u64,
    authority_event_id: VLBytes,
    recipient_claim_handle: VLBytes,
    issued_at_unix_ms: u64,
    expires_at_unix_ms: u64,
    inviter_account_id: VLBytes,
    inviter_participant_id: VLBytes,
    inviter_device_id: VLBytes,
    inviter_device_binding_id: VLBytes,
    nonce: VLBytes,
    claim_secret_commitment_sha256: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct SignedInviteEnvelopeV3 {
    schema_version: u16,
    payload: SignedInviteEnvelopePayloadV3,
    device_identity_certificate: VLBytes,
    signature: VLBytes,
}

pub fn generate_invite_claim_secret_preimage() -> Vec<u8> {
    use rand_core::{OsRng, RngCore};

    let mut secret = vec![0_u8; 32];
    OsRng.fill_bytes(&mut secret);
    secret
}

pub fn claim_secret_commitment_sha256(claim_secret_preimage: &[u8]) -> String {
    sha256_hex(claim_secret_preimage)
}

pub fn issue_signed_invite_envelope(
    signer: &OpenMlsDeviceSigningKeyPair,
    request: SignedInviteEnvelopeIssueRequest,
) -> Result<Vec<u8>, SignedInviteEnvelopeError> {
    validate_issue_request(&request)?;
    let payload = SignedInviteEnvelopePayloadV3 {
        schema_version: FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION,
        envelope_id: request.envelope_id.into_bytes().into(),
        space_id: request.space_id.into_bytes().into(),
        space_display_name: request.space_display_name.into_bytes().into(),
        inviter_display_name_present: u8::from(request.inviter_display_name.is_some()),
        inviter_display_name: request
            .inviter_display_name
            .unwrap_or_default()
            .into_bytes()
            .into(),
        role: request.role.into_bytes().into(),
        accepted_epoch: request.accepted_epoch,
        authority_event_id: request.authority_event_id.into_bytes().into(),
        recipient_claim_handle: request.recipient_claim_handle.into_bytes().into(),
        issued_at_unix_ms: request.issued_at_unix_ms,
        expires_at_unix_ms: request.expires_at_unix_ms,
        inviter_account_id: request.inviter_account_id.into_bytes().into(),
        inviter_participant_id: request.inviter_participant_id.into_bytes().into(),
        inviter_device_id: request.inviter_device_id.into_bytes().into(),
        inviter_device_binding_id: request.inviter_device_binding_id.into_bytes().into(),
        nonce: request.nonce.into(),
        claim_secret_commitment_sha256: request.claim_secret_commitment_sha256.into_bytes().into(),
    };
    let payload_bytes = payload_bytes_v3(&payload)?;
    let signature = sign_openmls_device_authority(signer, &payload_bytes)
        .map_err(SignedInviteEnvelopeError::IssueSignature)?;
    SignedInviteEnvelopeV3 {
        schema_version: FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION,
        payload,
        device_identity_certificate: request.device_identity_certificate_bytes.into(),
        signature: signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| SignedInviteEnvelopeError::IssueWire(error.into()))
}

pub fn verify_signed_invite_envelope(
    envelope_bytes: &[u8],
    context: &SignedInviteEnvelopeValidationContext,
) -> Result<VerifiedSignedInviteEnvelope, SignedInviteEnvelopeError> {
    if context.pinned_account_binding_public_key.is_empty()
        || context.current_authority_generation == 0
        || context.now_unix_ms == 0
    {
        return Err(SignedInviteEnvelopeError::EmptyField);
    }
    envelope_version_prefix(envelope_bytes)?;
    let envelope = decode_tls_exact_bytes::<SignedInviteEnvelopeV3>(envelope_bytes)
        .map_err(|error| SignedInviteEnvelopeError::VerifyWire(error.into()))?;
    if envelope.schema_version != FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION
        || envelope.payload.schema_version != FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION
    {
        return Err(SignedInviteEnvelopeError::UnsupportedVersion);
    }
    let payload_bytes = payload_bytes_v3(&envelope.payload)?;
    let payload = payload_v3_to_verified(&envelope.payload)?;
    let device_identity_certificate = envelope.device_identity_certificate.as_slice().to_vec();
    let signature = envelope.signature.as_slice().to_vec();
    if payload.expires_at_unix_ms <= context.now_unix_ms {
        return Err(SignedInviteEnvelopeError::Expired);
    }
    let device_identity = verify_device_identity_certificate(
        &device_identity_certificate,
        &context.pinned_account_binding_public_key,
        context.current_authority_generation,
    )
    .map_err(SignedInviteEnvelopeError::EnvelopeDeviceCertificate)?;
    if device_identity.account_id != payload.inviter_account_id
        || device_identity.device_binding_id != payload.inviter_device_binding_id
    {
        return Err(SignedInviteEnvelopeError::DeviceCertificatePayloadMismatch);
    }
    verify_openmls_device_authority(
        &device_identity.device_identity_public_key,
        &payload_bytes,
        &signature,
    )
    .map_err(SignedInviteEnvelopeError::VerifySignature)?;
    validate_fixed_invite_lifetime(payload.issued_at_unix_ms, payload.expires_at_unix_ms)?;
    Ok(VerifiedSignedInviteEnvelope {
        device_identity_certificate_bytes: device_identity_certificate,
        ..payload
    })
}

pub fn unverified_routing_fields_from_signed_invite_envelope(
    envelope_bytes: &[u8],
) -> Result<UnverifiedSignedInviteEnvelopeRoutingFields, SignedInviteEnvelopeError> {
    envelope_version_prefix(envelope_bytes)?;
    let envelope = decode_tls_exact_bytes::<SignedInviteEnvelopeV3>(envelope_bytes)
        .map_err(|error| SignedInviteEnvelopeError::RoutingWire(error.into()))?;
    if envelope.schema_version != FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION
        || envelope.payload.schema_version != FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION
    {
        return Err(SignedInviteEnvelopeError::UnsupportedVersion);
    }
    let payload = payload_v3_to_verified(&envelope.payload)?;
    validate_fixed_invite_lifetime(payload.issued_at_unix_ms, payload.expires_at_unix_ms)?;
    Ok(UnverifiedSignedInviteEnvelopeRoutingFields {
        envelope_id: payload.envelope_id,
        space_id: payload.space_id,
        space_display_name: payload.space_display_name,
        inviter_display_name: payload.inviter_display_name,
        role: payload.role,
        accepted_epoch: payload.accepted_epoch,
        authority_event_id: payload.authority_event_id,
        recipient_claim_handle: payload.recipient_claim_handle,
        issued_at_unix_ms: payload.issued_at_unix_ms,
        expires_at_unix_ms: payload.expires_at_unix_ms,
        inviter_account_id: payload.inviter_account_id,
        inviter_participant_id: payload.inviter_participant_id,
        inviter_device_id: payload.inviter_device_id,
        inviter_device_binding_id: payload.inviter_device_binding_id,
    })
}

pub fn validate_invite_envelope_claim_lifecycle(
    verified: &VerifiedSignedInviteEnvelope,
    lifecycle_state: InviteEnvelopeLifecycleState,
    claim_secret_preimage: &[u8],
    now_unix_ms: u64,
) -> Result<(), SignedInviteEnvelopeError> {
    match lifecycle_state {
        InviteEnvelopeLifecycleState::Pending => {}
        InviteEnvelopeLifecycleState::Consumed => return Err(SignedInviteEnvelopeError::Consumed),
        InviteEnvelopeLifecycleState::Revoked => return Err(SignedInviteEnvelopeError::Revoked),
    }
    if verified.expires_at_unix_ms <= now_unix_ms {
        return Err(SignedInviteEnvelopeError::Expired);
    }
    if claim_secret_commitment_sha256(claim_secret_preimage)
        != verified.claim_secret_commitment_sha256
    {
        return Err(SignedInviteEnvelopeError::WrongClaimSecretPreimage);
    }
    Ok(())
}

fn validate_issue_request(
    request: &SignedInviteEnvelopeIssueRequest,
) -> Result<(), SignedInviteEnvelopeError> {
    if request.envelope_id.trim().is_empty()
        || request.space_id.trim().is_empty()
        || !invite_space_display_name_is_valid(&request.space_display_name)
        || request
            .inviter_display_name
            .as_deref()
            .is_some_and(|value| crate::MemberDisplayName::parse(value).is_err())
        || request.role.trim().is_empty()
        || request.accepted_epoch == 0
        || request.authority_event_id.trim().is_empty()
        || request.recipient_claim_handle.trim().is_empty()
        || request.issued_at_unix_ms == 0
        || request.expires_at_unix_ms == 0
        || request.inviter_account_id.trim().is_empty()
        || request.inviter_participant_id.trim().is_empty()
        || request.inviter_device_id.trim().is_empty()
        || request.inviter_device_binding_id.trim().is_empty()
        || request.nonce.is_empty()
        || request.device_identity_certificate_bytes.is_empty()
    {
        return Err(SignedInviteEnvelopeError::EmptyField);
    }
    validate_fixed_invite_lifetime(request.issued_at_unix_ms, request.expires_at_unix_ms)?;
    validate_commitment(&request.claim_secret_commitment_sha256)
}

fn payload_v3_to_verified(
    payload: &SignedInviteEnvelopePayloadV3,
) -> Result<VerifiedSignedInviteEnvelope, SignedInviteEnvelopeError> {
    let verified = VerifiedSignedInviteEnvelope {
        envelope_id: bytes_to_string(payload.envelope_id.as_slice())?,
        space_id: bytes_to_string(payload.space_id.as_slice())?,
        space_display_name: bytes_to_string(payload.space_display_name.as_slice())?,
        inviter_display_name: match payload.inviter_display_name_present {
            0 if payload.inviter_display_name.as_slice().is_empty() => None,
            1 => Some(bytes_to_string(payload.inviter_display_name.as_slice())?),
            _ => return Err(SignedInviteEnvelopeError::MalformedEncoding),
        },
        role: bytes_to_string(payload.role.as_slice())?,
        accepted_epoch: payload.accepted_epoch,
        authority_event_id: bytes_to_string(payload.authority_event_id.as_slice())?,
        recipient_claim_handle: bytes_to_string(payload.recipient_claim_handle.as_slice())?,
        issued_at_unix_ms: payload.issued_at_unix_ms,
        expires_at_unix_ms: payload.expires_at_unix_ms,
        inviter_account_id: bytes_to_string(payload.inviter_account_id.as_slice())?,
        inviter_participant_id: bytes_to_string(payload.inviter_participant_id.as_slice())?,
        inviter_device_id: bytes_to_string(payload.inviter_device_id.as_slice())?,
        inviter_device_binding_id: bytes_to_string(payload.inviter_device_binding_id.as_slice())?,
        nonce: payload.nonce.as_slice().to_vec(),
        claim_secret_commitment_sha256: bytes_to_string(
            payload.claim_secret_commitment_sha256.as_slice(),
        )?,
        device_identity_certificate_bytes: Vec::new(),
    };
    if verified.envelope_id.trim().is_empty()
        || verified.space_id.trim().is_empty()
        || !invite_space_display_name_is_valid(&verified.space_display_name)
        || verified
            .inviter_display_name
            .as_deref()
            .is_some_and(|value| crate::MemberDisplayName::parse(value).is_err())
        || verified.role.trim().is_empty()
        || verified.accepted_epoch == 0
        || verified.authority_event_id.trim().is_empty()
        || verified.recipient_claim_handle.trim().is_empty()
        || verified.issued_at_unix_ms == 0
        || verified.expires_at_unix_ms == 0
        || verified.inviter_account_id.trim().is_empty()
        || verified.inviter_participant_id.trim().is_empty()
        || verified.inviter_device_id.trim().is_empty()
        || verified.inviter_device_binding_id.trim().is_empty()
        || verified.nonce.is_empty()
    {
        return Err(SignedInviteEnvelopeError::EmptyField);
    }
    validate_commitment(&verified.claim_secret_commitment_sha256)?;
    Ok(verified)
}

fn payload_bytes_v3(
    payload: &SignedInviteEnvelopePayloadV3,
) -> Result<Vec<u8>, SignedInviteEnvelopeError> {
    payload
        .tls_serialize_detached()
        .map_err(|error| SignedInviteEnvelopeError::PayloadWire(error.into()))
}

fn envelope_version_prefix(bytes: &[u8]) -> Result<u16, SignedInviteEnvelopeError> {
    if bytes.len() < 2 {
        return Err(SignedInviteEnvelopeError::MalformedEncoding);
    }
    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    if version != FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION {
        return Err(SignedInviteEnvelopeError::UnsupportedVersion);
    }
    Ok(version)
}

fn validate_fixed_invite_lifetime(
    issued_at_unix_ms: u64,
    expires_at_unix_ms: u64,
) -> Result<(), SignedInviteEnvelopeError> {
    if issued_at_unix_ms.checked_add(FACETS_PENDING_INVITE_EXPIRY_MS) != Some(expires_at_unix_ms) {
        return Err(SignedInviteEnvelopeError::InvalidLifetime);
    }
    Ok(())
}

fn validate_commitment(value: &str) -> Result<(), SignedInviteEnvelopeError> {
    if crate::Sha256Hex::parse(value).is_err() {
        return Err(SignedInviteEnvelopeError::InvalidCommitment);
    }
    Ok(())
}

fn bytes_to_string(bytes: &[u8]) -> Result<String, SignedInviteEnvelopeError> {
    String::from_utf8(bytes.to_vec()).map_err(|error| match error.utf8_error().error_len() {
        Some(_) => SignedInviteEnvelopeError::FieldUtf8Invalid,
        None => SignedInviteEnvelopeError::FieldUtf8Incomplete,
    })
}

pub fn invite_space_display_name_is_valid(value: &str) -> bool {
    !value.is_empty()
        && value.trim() == value
        && value.len() <= 200
        && !value
            .chars()
            .any(|character| character.is_control() || crate::is_hidden_direction_mark(character))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mls_key_package_sha256_hex;
    use crate::{
        account_binding_public_key_bytes, generate_openmls_device_signing_key_pair,
        issue_device_identity_certificate, DeviceIdentityCertificateIssueRequest, LocalRootSecret,
        FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
    };

    struct InviteFixture {
        envelope_bytes: Vec<u8>,
        context: SignedInviteEnvelopeValidationContext,
        claim_secret_preimage: Vec<u8>,
        device_signer: OpenMlsDeviceSigningKeyPair,
    }

    #[test]
    fn signed_invite_envelope_validates_against_pinned_binding_key() {
        let fixture = invite_fixture();

        let verified = verify_signed_invite_envelope(&fixture.envelope_bytes, &fixture.context)
            .expect("signed invite should verify");

        assert_eq!(verified.envelope_id, "envelope-a");
        assert_eq!(verified.space_id, "space-a");
        assert_eq!(verified.space_display_name, "Design Space");
        assert_eq!(
            verified.inviter_display_name.as_deref(),
            Some("Ada Lovelace")
        );
        assert_eq!(verified.role, "member");
        assert_eq!(verified.inviter_participant_id, "participant-a");
        assert_eq!(verified.recipient_claim_handle, "email:person@example.com");
        validate_invite_envelope_claim_lifecycle(
            &verified,
            InviteEnvelopeLifecycleState::Pending,
            &fixture.claim_secret_preimage,
            1_700_000_000_000,
        )
        .expect("pending lifecycle with correct preimage should validate");
    }

    #[test]
    fn signed_invite_envelope_tampering_with_signed_fields_fails_signature_validation() {
        for tamper in [
            TamperField::Role,
            TamperField::Space,
            TamperField::SpaceDisplayName,
            TamperField::InviterDisplayName,
            TamperField::Expiry,
            TamperField::ClaimHandle,
            TamperField::InviterParticipant,
            TamperField::Commitment,
        ] {
            let fixture = invite_fixture();
            let tampered = tamper_envelope_field(&fixture.envelope_bytes, tamper);

            assert_eq!(
                verify_signed_invite_envelope(&tampered, &fixture.context)
                    .unwrap_err()
                    .signed_invite_envelope_public_error(),
                SignedInviteEnvelopeError::SignatureInvalid,
                "tamper {tamper:?} should fail through the device signature"
            );
        }
    }

    #[test]
    fn signed_invite_envelope_rejects_a_valid_signature_over_a_nonstandard_lifetime() {
        let fixture = invite_fixture();
        let mut envelope =
            decode_tls_exact_bytes::<SignedInviteEnvelopeV3>(&fixture.envelope_bytes)
                .expect("test envelope should decode");
        envelope.payload.expires_at_unix_ms += 1;
        envelope.signature = sign_openmls_device_authority(
            &fixture.device_signer,
            &payload_bytes_v3(&envelope.payload).expect("changed payload should encode"),
        )
        .expect("changed payload should sign")
        .into();

        assert_eq!(
            verify_signed_invite_envelope(
                &envelope
                    .tls_serialize_detached()
                    .expect("changed envelope should encode"),
                &fixture.context,
            ),
            Err(SignedInviteEnvelopeError::InvalidLifetime)
        );
    }

    #[test]
    fn signed_invite_envelope_preserves_absent_inviter_name_as_typed_none() {
        let fixture = invite_fixture_with_inviter_display_name(None);

        let verified = verify_signed_invite_envelope(&fixture.envelope_bytes, &fixture.context)
            .expect("signed invite without an inviter name should verify");

        assert_eq!(verified.space_display_name, "Design Space");
        assert_eq!(verified.inviter_display_name, None);
    }

    #[test]
    fn signed_invite_envelope_rejects_bidi_display_controls() {
        let local_root =
            LocalRootSecret::from_bytes(vec![11_u8; 32]).expect("test root should build");
        let device_signer =
            generate_openmls_device_signing_key_pair().expect("device key should generate");
        let device_certificate = issue_device_identity_certificate(
            &local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                device_binding_id: "device-binding-a".to_string(),
                device_identity_public_key: device_signer.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device cert should issue");

        let error = issue_signed_invite_envelope(
            &device_signer,
            SignedInviteEnvelopeIssueRequest {
                envelope_id: "envelope-a".to_string(),
                space_id: "space-a".to_string(),
                space_display_name: "Design \u{202E}Space".to_string(),
                inviter_display_name: None,
                role: "member".to_string(),
                accepted_epoch: 7,
                authority_event_id: "authority-event-a".to_string(),
                recipient_claim_handle: "email:person@example.com".to_string(),
                issued_at_unix_ms: 1_697_494_400_000,
                expires_at_unix_ms: 1_700_086_400_000,
                inviter_account_id: "account-a".to_string(),
                inviter_participant_id: "participant-a".to_string(),
                inviter_device_id: "device-a".to_string(),
                inviter_device_binding_id: "device-binding-a".to_string(),
                nonce: vec![1, 2, 3, 4],
                claim_secret_commitment_sha256: claim_secret_commitment_sha256(
                    b"claim-secret-preimage",
                ),
                device_identity_certificate_bytes: device_certificate,
            },
        )
        .unwrap_err();

        assert_eq!(error, SignedInviteEnvelopeError::EmptyField);
    }

    #[test]
    fn signed_invite_envelope_lifecycle_rejects_consumed_expired_revoked_and_wrong_preimage() {
        let fixture = invite_fixture();
        let verified = verify_signed_invite_envelope(&fixture.envelope_bytes, &fixture.context)
            .expect("signed invite should verify");

        assert_eq!(
            validate_invite_envelope_claim_lifecycle(
                &verified,
                InviteEnvelopeLifecycleState::Consumed,
                &fixture.claim_secret_preimage,
                1_700_000_000_000,
            )
            .unwrap_err(),
            SignedInviteEnvelopeError::Consumed
        );
        assert_eq!(
            validate_invite_envelope_claim_lifecycle(
                &verified,
                InviteEnvelopeLifecycleState::Revoked,
                &fixture.claim_secret_preimage,
                1_700_000_000_000,
            )
            .unwrap_err(),
            SignedInviteEnvelopeError::Revoked
        );
        assert_eq!(
            validate_invite_envelope_claim_lifecycle(
                &verified,
                InviteEnvelopeLifecycleState::Pending,
                &fixture.claim_secret_preimage,
                verified.expires_at_unix_ms,
            )
            .unwrap_err(),
            SignedInviteEnvelopeError::Expired
        );
        assert_eq!(
            validate_invite_envelope_claim_lifecycle(
                &verified,
                InviteEnvelopeLifecycleState::Pending,
                b"wrong-claim-secret",
                1_700_000_000_000,
            )
            .unwrap_err(),
            SignedInviteEnvelopeError::WrongClaimSecretPreimage
        );
    }

    #[test]
    fn signed_invite_envelope_serializes_commitment_not_claim_secret_preimage() {
        let fixture = invite_fixture();
        let claim_secret = String::from_utf8(fixture.claim_secret_preimage.clone()).unwrap();
        let commitment = claim_secret_commitment_sha256(&fixture.claim_secret_preimage);
        let serialized = String::from_utf8_lossy(&fixture.envelope_bytes);

        assert!(!serialized.contains(&claim_secret));
        assert!(serialized.contains(&commitment));
    }

    #[derive(Debug, Clone, Copy)]
    enum TamperField {
        Role,
        Space,
        SpaceDisplayName,
        InviterDisplayName,
        Expiry,
        ClaimHandle,
        InviterParticipant,
        Commitment,
    }

    #[test]
    fn withdrawal_authenticates_the_exact_invitation_and_inviter_without_a_claim() {
        let fixture = invite_fixture();
        let root = LocalRootSecret::from_bytes(vec![11_u8; 32]).unwrap();
        let signer = generate_openmls_device_signing_key_pair().unwrap();
        let certificate = issue_device_identity_certificate(
            &root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "another-inviter-device".to_string(),
                device_binding_id: "another-inviter-binding".to_string(),
                device_identity_public_key: signer.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .unwrap();
        let withdrawal =
            issue_signed_invite_withdrawal(&signer, &certificate, &fixture.envelope_bytes).unwrap();
        assert_eq!(
            verify_signed_invite_withdrawal(&withdrawal, &fixture.envelope_bytes, &fixture.context),
            Ok(())
        );
        let mut claim_bound =
            decode_tls_exact_bytes::<SignedInviteAdmissionRejectionV1>(&withdrawal).unwrap();
        claim_bound.claimant_key_package_digest =
            mls_key_package_sha256_hex(b"claim").into_bytes().into();
        claim_bound.signature = sign_openmls_device_authority(
            &signer,
            &invite_admission_rejection_message(&claim_bound),
        )
        .unwrap()
        .into();
        let mut relabelled =
            decode_tls_exact_bytes::<SignedInviteAdmissionRejectionV1>(&withdrawal).unwrap();
        relabelled.reason += 1;
        let unrelated_signer = generate_openmls_device_signing_key_pair().unwrap();
        let uncertified = issue_signed_invite_withdrawal(
            &unrelated_signer,
            &certificate,
            &fixture.envelope_bytes,
        )
        .unwrap();
        for (label, bytes, envelope) in [
            (
                "withdrawal bound to a claim",
                claim_bound.tls_serialize_detached().unwrap(),
                fixture.envelope_bytes.clone(),
            ),
            (
                "reason changed after signing",
                relabelled.tls_serialize_detached().unwrap(),
                fixture.envelope_bytes.clone(),
            ),
            (
                "different invitation",
                withdrawal.clone(),
                invite_fixture().envelope_bytes,
            ),
            (
                "uncertified signer",
                uncertified,
                fixture.envelope_bytes.clone(),
            ),
        ] {
            assert!(
                verify_signed_invite_withdrawal(&bytes, &envelope, &fixture.context).is_err(),
                "{label}"
            );
        }
        assert_eq!(
            issue_signed_invite_withdrawal(&signer, &[], &fixture.envelope_bytes),
            Err(SignedInviteEnvelopeError::EmptyField)
        );
    }

    fn invite_fixture() -> InviteFixture {
        invite_fixture_with_inviter_display_name(Some("Ada Lovelace"))
    }

    fn envelope_naming_inviter_device(
        inviter_device_id: &str,
        inviter_device_binding_id: &str,
    ) -> (Vec<u8>, SignedInviteEnvelopeValidationContext) {
        let local_root =
            LocalRootSecret::from_bytes(vec![11_u8; 32]).expect("test root should build");
        let device_signer =
            generate_openmls_device_signing_key_pair().expect("device key should generate");
        let device_certificate = issue_device_identity_certificate(
            &local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                device_binding_id: "device-binding-a".to_string(),
                device_identity_public_key: device_signer.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device cert should issue");
        let envelope_bytes = issue_signed_invite_envelope(
            &device_signer,
            SignedInviteEnvelopeIssueRequest {
                envelope_id: "envelope-a".to_string(),
                space_id: "space-a".to_string(),
                space_display_name: "Design Space".to_string(),
                inviter_display_name: None,
                role: "member".to_string(),
                accepted_epoch: 7,
                authority_event_id: "authority-event-a".to_string(),
                recipient_claim_handle: "email:person@example.com".to_string(),
                issued_at_unix_ms: 1_697_494_400_000,
                expires_at_unix_ms: 1_700_086_400_000,
                inviter_account_id: "account-a".to_string(),
                inviter_participant_id: "participant-a".to_string(),
                inviter_device_id: inviter_device_id.to_string(),
                inviter_device_binding_id: inviter_device_binding_id.to_string(),
                nonce: vec![1, 2, 3, 4],
                claim_secret_commitment_sha256: claim_secret_commitment_sha256(
                    b"claim-secret-preimage",
                ),
                device_identity_certificate_bytes: device_certificate,
            },
        )
        .expect("signed invite should issue");
        (
            envelope_bytes,
            SignedInviteEnvelopeValidationContext {
                pinned_account_binding_public_key: account_binding_public_key_bytes(&local_root),
                current_authority_generation: 1,
                now_unix_ms: 1_700_000_000_000,
            },
        )
    }

    #[test]
    fn an_envelope_names_the_inviters_space_device_label_and_stays_bound_by_binding_id() {
        let label = "spacedevice-0123456789abcdef0123456789abcdef";
        let (bytes, context) = envelope_naming_inviter_device(label, "device-binding-a");
        let verified = verify_signed_invite_envelope(&bytes, &context).expect("label verifies");
        assert_eq!(verified.inviter_device_id, label);

        let (bytes, context) = envelope_naming_inviter_device(label, "device-binding-b");
        assert_eq!(
            verify_signed_invite_envelope(&bytes, &context).unwrap_err(),
            SignedInviteEnvelopeError::DeviceCertificatePayloadMismatch
        );
    }

    fn invite_fixture_with_inviter_display_name(
        inviter_display_name: Option<&str>,
    ) -> InviteFixture {
        let local_root =
            LocalRootSecret::from_bytes(vec![11_u8; 32]).expect("test root should build");
        let device_signer =
            generate_openmls_device_signing_key_pair().expect("device key should generate");
        let device_certificate = issue_device_identity_certificate(
            &local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                device_binding_id: "device-binding-a".to_string(),
                device_identity_public_key: device_signer.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device cert should issue");
        let claim_secret_preimage = b"claim-secret-preimage".to_vec();
        let envelope_bytes = issue_signed_invite_envelope(
            &device_signer,
            SignedInviteEnvelopeIssueRequest {
                envelope_id: "envelope-a".to_string(),
                space_id: "space-a".to_string(),
                space_display_name: "Design Space".to_string(),
                inviter_display_name: inviter_display_name.map(str::to_string),
                role: "member".to_string(),
                accepted_epoch: 7,
                authority_event_id: "authority-event-a".to_string(),
                recipient_claim_handle: "email:person@example.com".to_string(),
                issued_at_unix_ms: 1_697_494_400_000,
                expires_at_unix_ms: 1_700_086_400_000,
                inviter_account_id: "account-a".to_string(),
                inviter_participant_id: "participant-a".to_string(),
                inviter_device_id: "device-a".to_string(),
                inviter_device_binding_id: "device-binding-a".to_string(),
                nonce: vec![1, 2, 3, 4],
                claim_secret_commitment_sha256: claim_secret_commitment_sha256(
                    &claim_secret_preimage,
                ),
                device_identity_certificate_bytes: device_certificate,
            },
        )
        .expect("signed invite should issue");

        InviteFixture {
            envelope_bytes,
            context: SignedInviteEnvelopeValidationContext {
                pinned_account_binding_public_key: account_binding_public_key_bytes(&local_root),
                current_authority_generation: 1,
                now_unix_ms: 1_700_000_000_000,
            },
            claim_secret_preimage,
            device_signer,
        }
    }

    fn tamper_envelope_field(envelope_bytes: &[u8], tamper: TamperField) -> Vec<u8> {
        let mut envelope = decode_tls_exact_bytes::<SignedInviteEnvelopeV3>(envelope_bytes)
            .expect("test envelope should decode");
        match tamper {
            TamperField::Role => envelope.payload.role = b"owner".to_vec().into(),
            TamperField::Space => envelope.payload.space_id = b"space-b".to_vec().into(),
            TamperField::SpaceDisplayName => {
                envelope.payload.space_display_name = b"Hostile Space".to_vec().into()
            }
            TamperField::InviterDisplayName => {
                envelope.payload.inviter_display_name = b"Mallory".to_vec().into()
            }
            TamperField::Expiry => envelope.payload.expires_at_unix_ms += 1,
            TamperField::ClaimHandle => {
                envelope.payload.recipient_claim_handle = b"email:other@example.com".to_vec().into()
            }
            TamperField::InviterParticipant => {
                envelope.payload.inviter_participant_id = b"participant-b".to_vec().into()
            }
            TamperField::Commitment => {
                envelope.payload.claim_secret_commitment_sha256 =
                    claim_secret_commitment_sha256(b"other-secret")
                        .into_bytes()
                        .into()
            }
        }
        envelope
            .tls_serialize_detached()
            .expect("tampered envelope should encode")
    }
}

#[derive(Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct SignedInviteAdmissionRejectionV1 {
    schema_version: u16,
    signed_envelope_digest: VLBytes,
    claimant_key_package_digest: VLBytes,
    reason: u8,
    device_identity_certificate: VLBytes,
    signature: VLBytes,
}

fn invite_admission_rejection_message(rejection: &SignedInviteAdmissionRejectionV1) -> Vec<u8> {
    let mut message = b"facets.invite-admission-rejection.v1\0".to_vec();
    message.extend_from_slice(&rejection.schema_version.to_be_bytes());
    message.extend_from_slice(rejection.signed_envelope_digest.as_slice());
    message.extend_from_slice(rejection.claimant_key_package_digest.as_slice());
    message.push(rejection.reason);
    message
        .extend_from_slice(sha256_hex(rejection.device_identity_certificate.as_slice()).as_bytes());
    message
}

const INVITE_REJECTION_REASON_WITHDRAWN: u8 = 2;

pub fn issue_signed_invite_withdrawal(
    signer: &OpenMlsDeviceSigningKeyPair,
    device_identity_certificate_bytes: &[u8],
    signed_envelope_bytes: &[u8],
) -> Result<Vec<u8>, SignedInviteEnvelopeError> {
    if signed_envelope_bytes.is_empty() || device_identity_certificate_bytes.is_empty() {
        return Err(SignedInviteEnvelopeError::EmptyField);
    }
    let mut withdrawal = SignedInviteAdmissionRejectionV1 {
        schema_version: 1,
        signed_envelope_digest: invite_package_sha256_hex(signed_envelope_bytes)
            .into_bytes()
            .into(),
        claimant_key_package_digest: Vec::new().into(),
        reason: INVITE_REJECTION_REASON_WITHDRAWN,
        device_identity_certificate: device_identity_certificate_bytes.to_vec().into(),
        signature: Vec::new().into(),
    };
    withdrawal.signature =
        sign_openmls_device_authority(signer, &invite_admission_rejection_message(&withdrawal))
            .map_err(SignedInviteEnvelopeError::WithdrawalIssueSignature)?
            .into();
    withdrawal
        .tls_serialize_detached()
        .map_err(|error| SignedInviteEnvelopeError::WithdrawalIssueWire(error.into()))
}

pub fn verify_signed_invite_withdrawal(
    withdrawal_bytes: &[u8],
    signed_envelope_bytes: &[u8],
    context: &SignedInviteEnvelopeValidationContext,
) -> Result<(), SignedInviteEnvelopeError> {
    let envelope = verify_signed_invite_envelope(signed_envelope_bytes, context)?;
    let withdrawal =
        decode_tls_exact_bytes::<SignedInviteAdmissionRejectionV1>(withdrawal_bytes)
            .map_err(|error| SignedInviteEnvelopeError::WithdrawalVerifyWire(error.into()))?;
    let identity = verify_device_identity_certificate(
        withdrawal.device_identity_certificate.as_slice(),
        &context.pinned_account_binding_public_key,
        context.current_authority_generation,
    )
    .map_err(SignedInviteEnvelopeError::WithdrawalDeviceCertificate)?;
    if identity.account_id != envelope.inviter_account_id {
        return Err(SignedInviteEnvelopeError::DeviceCertificatePayloadMismatch);
    }
    if withdrawal.schema_version != 1 || withdrawal.reason != INVITE_REJECTION_REASON_WITHDRAWN {
        return Err(SignedInviteEnvelopeError::UnsupportedVersion);
    }
    if withdrawal.signed_envelope_digest.as_slice()
        != invite_package_sha256_hex(signed_envelope_bytes).as_bytes()
        || !withdrawal.claimant_key_package_digest.as_slice().is_empty()
    {
        return Err(SignedInviteEnvelopeError::InvalidCommitment);
    }
    verify_openmls_device_authority(
        &identity.device_identity_public_key,
        &invite_admission_rejection_message(&withdrawal),
        withdrawal.signature.as_slice(),
    )
    .map_err(SignedInviteEnvelopeError::WithdrawalVerifySignature)
}
