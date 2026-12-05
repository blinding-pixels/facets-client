use std::fmt;

use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use crate::{
    sign_openmls_device_authority, verify_openmls_device_authority, OpenMlsDeviceSigningKeyPair,
};

pub const FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION: u16 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossAccountClaimPackageError {
    MalformedEncoding,
    UnsupportedVersion,
    EmptyField,
    SignatureInvalid,
    IssueSignature(crate::EnvelopeCryptoError),
    IssueWire(crate::TlsCodecFailure),
    ParseWire(crate::TlsCodecFailure),
    EncodeWire(crate::TlsCodecFailure),
    VerifySignature(crate::EnvelopeCryptoError),
    PayloadWire(crate::TlsCodecFailure),
    EnvelopeIdUtf8Invalid,
    EnvelopeIdUtf8Incomplete,
}

impl CrossAccountClaimPackageError {
    pub fn cross_account_claim_package_public_error(&self) -> Self {
        match self {
            Self::MalformedEncoding => Self::MalformedEncoding,
            Self::UnsupportedVersion => Self::UnsupportedVersion,
            Self::EmptyField => Self::EmptyField,
            Self::SignatureInvalid => Self::SignatureInvalid,
            Self::IssueSignature(..) => Self::SignatureInvalid,
            Self::IssueWire(_) => Self::MalformedEncoding,
            Self::ParseWire(_) => Self::MalformedEncoding,
            Self::EncodeWire(_) => Self::MalformedEncoding,
            Self::VerifySignature(..) => Self::SignatureInvalid,
            Self::PayloadWire(_) => Self::MalformedEncoding,
            Self::EnvelopeIdUtf8Invalid => Self::MalformedEncoding,
            Self::EnvelopeIdUtf8Incomplete => Self::MalformedEncoding,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CrossAccountClaimPackageIssueRequest {
    pub envelope_id: String,
    pub claim_secret_preimage: Vec<u8>,
    pub claimant_identity_assertion_bytes: Vec<u8>,
    pub claimant_key_package_bytes: Vec<u8>,
    pub claimant_authority_generation: u64,
    pub claimant_profile_key_capsule: Vec<u8>,
}

impl fmt::Debug for CrossAccountClaimPackageIssueRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CrossAccountClaimPackageIssueRequest")
            .field("envelope_id", &self.envelope_id)
            .field(
                "claim_secret_preimage",
                &format_args!("<redacted:{}>", self.claim_secret_preimage.len()),
            )
            .field(
                "claimant_identity_assertion_bytes",
                &format_args!(
                    "<redacted:{}>",
                    self.claimant_identity_assertion_bytes.len()
                ),
            )
            .field(
                "claimant_key_package_bytes",
                &format_args!("<redacted:{}>", self.claimant_key_package_bytes.len()),
            )
            .field(
                "claimant_authority_generation",
                &self.claimant_authority_generation,
            )
            .field(
                "claimant_profile_key_capsule",
                &format_args!("<ciphertext:{}>", self.claimant_profile_key_capsule.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CrossAccountClaimPackage {
    pub envelope_id: String,
    pub claim_secret_preimage: Vec<u8>,
    pub claimant_identity_assertion_bytes: Vec<u8>,
    pub claimant_key_package_bytes: Vec<u8>,
    pub claimant_authority_generation: u64,
    pub claimant_profile_key_capsule: Vec<u8>,
    pub claimant_device_identity_signature: Vec<u8>,
}

impl fmt::Debug for CrossAccountClaimPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CrossAccountClaimPackage")
            .field("envelope_id", &self.envelope_id)
            .field(
                "claim_secret_preimage",
                &format_args!("<redacted:{}>", self.claim_secret_preimage.len()),
            )
            .field(
                "claimant_identity_assertion_bytes",
                &format_args!(
                    "<redacted:{}>",
                    self.claimant_identity_assertion_bytes.len()
                ),
            )
            .field(
                "claimant_key_package_bytes",
                &format_args!("<redacted:{}>", self.claimant_key_package_bytes.len()),
            )
            .field(
                "claimant_authority_generation",
                &self.claimant_authority_generation,
            )
            .field(
                "claimant_profile_key_capsule",
                &format_args!("<ciphertext:{}>", self.claimant_profile_key_capsule.len()),
            )
            .field(
                "claimant_device_identity_signature",
                &format_args!(
                    "<redacted:{}>",
                    self.claimant_device_identity_signature.len()
                ),
            )
            .finish()
    }
}

#[derive(PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct CrossAccountClaimPackagePayloadV2 {
    schema_version: u16,
    envelope_id: VLBytes,
    claim_secret_preimage: crate::secret_wire_bytes::SecretWireBytes,
    claimant_identity_assertion_bytes: VLBytes,
    claimant_key_package_bytes: VLBytes,
    claimant_authority_generation: u64,
    claimant_profile_key_capsule: VLBytes,
}

#[derive(PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct CrossAccountClaimPackageV2 {
    schema_version: u16,
    payload: CrossAccountClaimPackagePayloadV2,
    claimant_device_identity_signature: VLBytes,
}

pub fn issue_cross_account_claim_package(
    signer: &OpenMlsDeviceSigningKeyPair,
    request: CrossAccountClaimPackageIssueRequest,
) -> Result<Vec<u8>, CrossAccountClaimPackageError> {
    validate_claim_package_issue_request(&request)?;
    let payload = claim_package_payload_from_request(request);
    let payload_bytes = claim_package_payload_bytes(&payload)?;
    let signature = sign_openmls_device_authority(signer, &payload_bytes)
        .map_err(CrossAccountClaimPackageError::IssueSignature)?;
    CrossAccountClaimPackageV2 {
        schema_version: FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION,
        payload,
        claimant_device_identity_signature: signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| CrossAccountClaimPackageError::IssueWire(error.into()))
}

pub fn parse_cross_account_claim_package(
    bytes: &[u8],
) -> Result<CrossAccountClaimPackage, CrossAccountClaimPackageError> {
    ensure_version_prefix(bytes, FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION)?;
    let wire = decode_tls_exact_bytes::<CrossAccountClaimPackageV2>(bytes)
        .map_err(|error| CrossAccountClaimPackageError::ParseWire(error.into()))?;
    if wire.schema_version != FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION
        || wire.payload.schema_version != FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION
    {
        return Err(CrossAccountClaimPackageError::UnsupportedVersion);
    }
    let package = CrossAccountClaimPackage {
        envelope_id: bytes_to_string(wire.payload.envelope_id.as_slice())?,
        claim_secret_preimage: wire.payload.claim_secret_preimage.as_slice().to_vec(),
        claimant_identity_assertion_bytes: wire
            .payload
            .claimant_identity_assertion_bytes
            .as_slice()
            .to_vec(),
        claimant_key_package_bytes: wire.payload.claimant_key_package_bytes.as_slice().to_vec(),
        claimant_authority_generation: wire.payload.claimant_authority_generation,
        claimant_profile_key_capsule: wire
            .payload
            .claimant_profile_key_capsule
            .as_slice()
            .to_vec(),
        claimant_device_identity_signature: wire
            .claimant_device_identity_signature
            .as_slice()
            .to_vec(),
    };
    validate_claim_package(&package)?;
    Ok(package)
}

pub fn encode_cross_account_claim_package(
    package: &CrossAccountClaimPackage,
) -> Result<Vec<u8>, CrossAccountClaimPackageError> {
    validate_claim_package(package)?;
    CrossAccountClaimPackageV2 {
        schema_version: FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION,
        payload: claim_package_payload_from_package(package),
        claimant_device_identity_signature: package
            .claimant_device_identity_signature
            .clone()
            .into(),
    }
    .tls_serialize_detached()
    .map_err(|error| CrossAccountClaimPackageError::EncodeWire(error.into()))
}

pub fn verify_cross_account_claim_package_signature(
    package: &CrossAccountClaimPackage,
    claimant_device_identity_public_key: &[u8],
) -> Result<(), CrossAccountClaimPackageError> {
    if claimant_device_identity_public_key.is_empty() {
        return Err(CrossAccountClaimPackageError::EmptyField);
    }
    validate_claim_package(package)?;
    let payload = claim_package_payload_from_package(package);
    let payload_bytes = claim_package_payload_bytes(&payload)?;
    verify_openmls_device_authority(
        claimant_device_identity_public_key,
        &payload_bytes,
        &package.claimant_device_identity_signature,
    )
    .map_err(CrossAccountClaimPackageError::VerifySignature)
}

fn validate_claim_package_issue_request(
    request: &CrossAccountClaimPackageIssueRequest,
) -> Result<(), CrossAccountClaimPackageError> {
    if request.envelope_id.trim().is_empty()
        || request.claim_secret_preimage.is_empty()
        || request.claimant_identity_assertion_bytes.is_empty()
        || request.claimant_key_package_bytes.is_empty()
        || request.claimant_authority_generation == 0
    {
        return Err(CrossAccountClaimPackageError::EmptyField);
    }
    Ok(())
}

fn validate_claim_package(
    package: &CrossAccountClaimPackage,
) -> Result<(), CrossAccountClaimPackageError> {
    if package.envelope_id.trim().is_empty()
        || package.claim_secret_preimage.is_empty()
        || package.claimant_identity_assertion_bytes.is_empty()
        || package.claimant_key_package_bytes.is_empty()
        || package.claimant_authority_generation == 0
        || package.claimant_device_identity_signature.is_empty()
    {
        return Err(CrossAccountClaimPackageError::EmptyField);
    }
    Ok(())
}

fn claim_package_payload_from_request(
    request: CrossAccountClaimPackageIssueRequest,
) -> CrossAccountClaimPackagePayloadV2 {
    CrossAccountClaimPackagePayloadV2 {
        schema_version: FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION,
        envelope_id: request.envelope_id.into_bytes().into(),
        claim_secret_preimage: crate::secret_wire_bytes::SecretWireBytes::from_vec(
            request.claim_secret_preimage,
        ),
        claimant_identity_assertion_bytes: request.claimant_identity_assertion_bytes.into(),
        claimant_key_package_bytes: request.claimant_key_package_bytes.into(),
        claimant_authority_generation: request.claimant_authority_generation,
        claimant_profile_key_capsule: request.claimant_profile_key_capsule.into(),
    }
}

fn claim_package_payload_from_package(
    package: &CrossAccountClaimPackage,
) -> CrossAccountClaimPackagePayloadV2 {
    CrossAccountClaimPackagePayloadV2 {
        schema_version: FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION,
        envelope_id: package.envelope_id.clone().into_bytes().into(),
        claim_secret_preimage: crate::secret_wire_bytes::SecretWireBytes::from_vec(
            package.claim_secret_preimage.clone(),
        ),
        claimant_identity_assertion_bytes: package.claimant_identity_assertion_bytes.clone().into(),
        claimant_key_package_bytes: package.claimant_key_package_bytes.clone().into(),
        claimant_authority_generation: package.claimant_authority_generation,
        claimant_profile_key_capsule: package.claimant_profile_key_capsule.clone().into(),
    }
}

fn claim_package_payload_bytes(
    payload: &CrossAccountClaimPackagePayloadV2,
) -> Result<Vec<u8>, CrossAccountClaimPackageError> {
    payload
        .tls_serialize_detached()
        .map_err(|error| CrossAccountClaimPackageError::PayloadWire(error.into()))
}

fn ensure_version_prefix(
    bytes: &[u8],
    expected_version: u16,
) -> Result<(), CrossAccountClaimPackageError> {
    if bytes.len() < 2 {
        return Err(CrossAccountClaimPackageError::MalformedEncoding);
    }
    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    if version != expected_version {
        return Err(CrossAccountClaimPackageError::UnsupportedVersion);
    }
    Ok(())
}

fn bytes_to_string(bytes: &[u8]) -> Result<String, CrossAccountClaimPackageError> {
    String::from_utf8(bytes.to_vec()).map_err(|error| match error.utf8_error().error_len() {
        Some(_) => CrossAccountClaimPackageError::EnvelopeIdUtf8Invalid,
        None => CrossAccountClaimPackageError::EnvelopeIdUtf8Incomplete,
    })
}

#[cfg(test)]
mod tests {
    use super::super::delivered_invite_material::{
        encode_delivered_invite_envelope_package, parse_delivered_invite_envelope_package,
        DeliveredInviteEnvelopePackage, DeliveredInviteMaterialError, InviteEnvelopeLifecycleState,
    };
    use super::*;
    use crate::{
        account_binding_public_key_bytes, attach_clerk_countersignature_to_identity_assertion,
        claim_secret_commitment_sha256, clerk_jwks_snapshot_sha256_hex,
        export_openmls_device_signing_key_pair_bytes, generate_openmls_device_signing_key_pair,
        generate_openmls_key_package_bytes_for_certified_device,
        identity_assertion_account_binding_public_key_sha256_base64url,
        identity_assertion_digest_input,
        identity_assertion_invite_inbox_public_key_sha256_base64url, invite_inbox_public_key_bytes,
        issue_device_identity_certificate, issue_mls_leaf_certificate,
        issue_self_signed_identity_assertion, issue_signed_invite_envelope, open_invite_capsule,
        seal_invite_capsule, validate_invite_envelope_claim_lifecycle,
        validate_openmls_key_package_facets_credential_chain,
        verify_countersigned_identity_assertion_with_fixture_authorized_party,
        verify_signed_invite_envelope, ArchivedClerkCounterJwtJwk, ClerkCounterJwtClaims,
        ClerkCounterJwtField, ClerkCounterJwtKeyHistory, DeviceIdentityCertificateIssueRequest,
        FacetsMlsCredentialChainValidationContext, IdentityAssertionIssueRequest,
        IdentityAssertionVerificationError, InviteCapsuleRouting, LocalRootSecret,
        MlsLeafCertificateIssueRequest, OpenInviteCapsuleRequest, SealInviteCapsuleRequest,
        SignedInviteEnvelopeIssueRequest, SignedInviteEnvelopeValidationContext,
        FACETS_CLERK_COUNTER_JWT_AUDIENCE, FACETS_CLERK_COUNTER_JWT_BINDING_MODE,
        FACETS_CLERK_COUNTER_JWT_FORMAT_TAG, FACETS_CLERK_COUNTER_JWT_SCHEMA,
        FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID, FACETS_IDENTITY_ASSERTION_DIGEST_SUITE,
        FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
        FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1, FIXTURE_COUNTER_JWT_AUTHORIZED_PARTY,
    };
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };

    #[test]
    fn delivered_invite_envelope_package_round_trips_and_redacts_claim_secret() {
        let local_root_bytes = vec![9_u8; 32];
        let local_root =
            LocalRootSecret::from_bytes(local_root_bytes.clone()).expect("root should build");
        let inviter_device =
            generate_openmls_device_signing_key_pair().expect("device key should generate");
        let (_public_key, private_key) =
            export_openmls_device_signing_key_pair_bytes(&inviter_device);
        let claim_secret_preimage = b"delivered-package-claim-secret-preimage".to_vec();
        let envelope = signed_invite_envelope_fixture(
            &local_root,
            &inviter_device,
            "envelope-transport-a",
            "email:person@example.com",
            &claim_secret_preimage,
        );
        let package = DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: envelope.clone(),
            envelope_id: "envelope-transport-a".to_string(),
            recipient_claim_handle: "email:person@example.com".to_string(),
            claim_secret_preimage: claim_secret_preimage.clone(),
            member_registration_token: vec![5_u8; 32],
            expires_at_unix_ms: 1_700_086_400_000,
            lifecycle_state: InviteEnvelopeLifecycleState::Pending,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: None,
        };

        let encoded = encode_delivered_invite_envelope_package(&package)
            .expect("delivered envelope package should encode");
        let parsed = parse_delivered_invite_envelope_package(&encoded)
            .expect("delivered envelope package should parse");
        assert_eq!(parsed, package);
        assert_eq!(
            encode_delivered_invite_envelope_package(&parsed)
                .expect("parsed package should re-encode"),
            encoded
        );

        let verified = verify_signed_invite_envelope(
            &parsed.signed_invite_envelope_bytes,
            &SignedInviteEnvelopeValidationContext {
                pinned_account_binding_public_key: account_binding_public_key_bytes(&local_root),
                current_authority_generation: 1,
                now_unix_ms: 1_700_000_000_000,
            },
        )
        .expect("wrapped signed envelope bytes should verify unchanged");
        assert_eq!(verified.envelope_id, parsed.envelope_id);
        assert_eq!(
            verified.recipient_claim_handle,
            parsed.recipient_claim_handle
        );
        assert_eq!(verified.expires_at_unix_ms, parsed.expires_at_unix_ms);

        assert_eq!(parsed.claim_secret_preimage, claim_secret_preimage);
        assert!(contains_subslice(&encoded, &claim_secret_preimage));
        assert!(!format!("{parsed:?}").contains("delivered-package-claim-secret-preimage"));
        assert!(!contains_subslice(&encoded, &local_root_bytes));
        assert!(!contains_subslice(&encoded, &private_key));
    }

    #[test]
    fn delivered_invite_envelope_package_rejects_empty_claim_secret_preimage() {
        let package = DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: b"signed-envelope".to_vec(),
            envelope_id: "envelope-a".to_string(),
            recipient_claim_handle: "email:person@example.com".to_string(),
            claim_secret_preimage: Vec::new(),
            member_registration_token: vec![5_u8; 32],
            expires_at_unix_ms: 1,
            lifecycle_state: InviteEnvelopeLifecycleState::Pending,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: None,
        };

        assert_eq!(
            encode_delivered_invite_envelope_package(&package),
            Err(DeliveredInviteMaterialError::EmptyField)
        );
    }

    #[test]
    fn delivered_invite_envelope_package_rejects_v1_schema_payload() {
        let package = DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: b"signed-envelope".to_vec(),
            envelope_id: "envelope-a".to_string(),
            recipient_claim_handle: "email:person@example.com".to_string(),
            claim_secret_preimage: b"claim-secret-preimage".to_vec(),
            member_registration_token: vec![5_u8; 32],
            expires_at_unix_ms: 1,
            lifecycle_state: InviteEnvelopeLifecycleState::Pending,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: None,
        };
        let mut encoded = encode_delivered_invite_envelope_package(&package)
            .expect("fixture package should encode");
        encoded[0..2].copy_from_slice(&1_u16.to_be_bytes());

        assert_eq!(
            parse_delivered_invite_envelope_package(&encoded),
            Err(DeliveredInviteMaterialError::UnsupportedVersion)
        );
    }

    #[test]
    fn cross_account_claim_package_round_trips_and_feeds_existing_validators() {
        let claim_secret_generating_secret =
            b"claim-secret-rng-seed-not-carried-over-transport".to_vec();
        let claim_secret_preimage = b"transport-claim-secret-preimage".to_vec();
        let claimant_root_bytes = vec![11_u8; 32];
        let claimant_root =
            LocalRootSecret::from_bytes(claimant_root_bytes.clone()).expect("root should build");
        let assertion_fixture = countersigned_assertion_fixture(
            &claimant_root,
            "claimant-account",
            "clerk-subject-claimant",
            4,
            "person@example.com",
        );
        let certified = certified_key_package_fixture(
            &claimant_root,
            "claimant-account",
            "claimant-device",
            "claimant-device-binding",
            "claimant-participant",
            4,
        );
        let (_public_key, device_private_key) =
            export_openmls_device_signing_key_pair_bytes(&certified.device_identity);
        let inviter_root =
            LocalRootSecret::from_bytes(vec![13_u8; 32]).expect("inviter root should build");
        let profile_key = vec![7_u8; 32];
        let profile_key_routing = InviteCapsuleRouting {
            envelope_id: "envelope-transport-a".to_string(),
            recipient_account_id: "inviter-account".to_string(),
            recipient_claim_handle: "member-display:v1".to_string(),
            recipient_authority_generation: 1,
        };
        let profile_key_capsule = seal_invite_capsule(SealInviteCapsuleRequest {
            routing: profile_key_routing.clone(),
            recipient_invite_inbox_public_key: invite_inbox_public_key_bytes(&inviter_root)
                .expect("invite inbox key"),
            plaintext_package_bytes: profile_key.clone(),
        })
        .expect("member display capsule should seal");

        let issued = issue_cross_account_claim_package(
            &certified.device_identity,
            CrossAccountClaimPackageIssueRequest {
                envelope_id: "envelope-transport-a".to_string(),
                claim_secret_preimage: claim_secret_preimage.clone(),
                claimant_identity_assertion_bytes: assertion_fixture.assertion_bytes.clone(),
                claimant_key_package_bytes: certified.key_package_bytes.clone(),
                claimant_authority_generation: 4,
                claimant_profile_key_capsule: profile_key_capsule.clone(),
            },
        )
        .expect("claim package should issue");
        let parsed =
            parse_cross_account_claim_package(&issued).expect("claim package should parse");
        assert_eq!(
            encode_cross_account_claim_package(&parsed).expect("parsed package should re-encode"),
            issued
        );
        assert_eq!(parsed.envelope_id, "envelope-transport-a");
        assert_eq!(parsed.claim_secret_preimage, claim_secret_preimage);
        assert_eq!(parsed.claimant_authority_generation, 4);
        assert_eq!(parsed.claimant_profile_key_capsule, profile_key_capsule);
        assert!(!contains_subslice(&issued, &profile_key));
        assert_eq!(
            open_invite_capsule(
                &inviter_root,
                OpenInviteCapsuleRequest {
                    routing: profile_key_routing,
                    sealed_capsule_bytes: parsed.claimant_profile_key_capsule.clone(),
                },
            )
            .expect("inviter should open member display capsule"),
            profile_key
        );
        assert!(contains_subslice(&issued, &claim_secret_preimage));
        assert!(!contains_subslice(&issued, &claim_secret_generating_secret));
        assert!(!contains_subslice(&issued, &claimant_root_bytes));
        assert!(!contains_subslice(&issued, &device_private_key));
        assert!(!format!("{parsed:?}").contains("transport-claim-secret-preimage"));

        let verified_assertion =
            verify_countersigned_identity_assertion_with_fixture_authorized_party(
                &parsed.claimant_identity_assertion_bytes,
                &assertion_fixture.key_history,
                None,
            )
            .expect("claim package assertion bytes should feed existing assertion verifier");
        assert_eq!(verified_assertion.facets_account_id, "claimant-account");
        assert_eq!(
            verified_assertion.authority_generation,
            parsed.claimant_authority_generation
        );

        let key_package = validate_openmls_key_package_facets_credential_chain(
            &parsed.claimant_key_package_bytes,
            &certified.validation_context,
        )
        .expect("claim package KeyPackage bytes should feed existing chain validator");
        verify_cross_account_claim_package_signature(
            &parsed,
            &key_package
                .credential_chain
                .device_identity
                .device_identity_public_key,
        )
        .expect("claim package signature should verify against certified device identity key");

        let inviter_device =
            generate_openmls_device_signing_key_pair().expect("inviter key should generate");
        let signed_envelope = signed_invite_envelope_fixture(
            &inviter_root,
            &inviter_device,
            &parsed.envelope_id,
            "email:person@example.com",
            &parsed.claim_secret_preimage,
        );
        let verified_envelope = verify_signed_invite_envelope(
            &signed_envelope,
            &SignedInviteEnvelopeValidationContext {
                pinned_account_binding_public_key: account_binding_public_key_bytes(&inviter_root),
                current_authority_generation: 1,
                now_unix_ms: 1_700_000_000_000,
            },
        )
        .expect("signed envelope should verify");
        validate_invite_envelope_claim_lifecycle(
            &verified_envelope,
            crate::InviteEnvelopeLifecycleState::Pending,
            &parsed.claim_secret_preimage,
            1_700_000_000_000,
        )
        .expect("claim package preimage should feed existing lifecycle validator");
    }

    #[test]
    fn delivered_invite_envelope_lifecycle_state_is_structural() {
        let mut package = DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: b"signed-envelope".to_vec(),
            envelope_id: "envelope-a".to_string(),
            recipient_claim_handle: "email:person@example.com".to_string(),
            claim_secret_preimage: b"claim-secret-preimage".to_vec(),
            member_registration_token: vec![5_u8; 32],
            expires_at_unix_ms: 1,
            lifecycle_state: InviteEnvelopeLifecycleState::Consumed,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: None,
        };

        assert_eq!(
            encode_delivered_invite_envelope_package(&package),
            Err(DeliveredInviteMaterialError::InvalidLifecycleTimestamps)
        );
        package.consumed_at_unix_ms = Some(2);
        let encoded = encode_delivered_invite_envelope_package(&package)
            .expect("consumed package should encode with consumed timestamp");
        let parsed = parse_delivered_invite_envelope_package(&encoded)
            .expect("consumed package should parse");
        assert_eq!(
            parsed.lifecycle_state,
            InviteEnvelopeLifecycleState::Consumed
        );
        assert_eq!(parsed.consumed_at_unix_ms, Some(2));
    }

    struct AssertionFixture {
        assertion_bytes: Vec<u8>,
        key_history: TestKeyHistory,
    }

    #[derive(Clone)]
    struct TestKeyHistory {
        entry_id: String,
        issuer_url: String,
        kid: String,
        jwks_snapshot_sha256: String,
        jwk_json: Vec<u8>,
    }

    impl ClerkCounterJwtKeyHistory for TestKeyHistory {
        fn lookup_jwks_by_issuer_and_kid(
            &self,
            issuer_url: &str,
            kid: &str,
        ) -> Result<Vec<ArchivedClerkCounterJwtJwk>, IdentityAssertionVerificationError> {
            if issuer_url == self.issuer_url && kid == self.kid {
                Ok(vec![ArchivedClerkCounterJwtJwk {
                    key_history_entry_id: self.entry_id.clone(),
                    jwks_snapshot_sha256: self.jwks_snapshot_sha256.clone(),
                    jwk_json: self.jwk_json.clone(),
                }])
            } else {
                Ok(Vec::new())
            }
        }

        fn verify_jwks_snapshot_sha256(
            &self,
            entry_id: &str,
            jwks_snapshot_sha256: &str,
        ) -> Result<bool, IdentityAssertionVerificationError> {
            Ok(entry_id == self.entry_id && jwks_snapshot_sha256 == self.jwks_snapshot_sha256)
        }
    }

    struct CertifiedKeyPackageFixture {
        device_identity: OpenMlsDeviceSigningKeyPair,
        key_package_bytes: Vec<u8>,
        validation_context: FacetsMlsCredentialChainValidationContext,
    }

    fn signed_invite_envelope_fixture(
        local_root: &LocalRootSecret,
        device_identity: &OpenMlsDeviceSigningKeyPair,
        envelope_id: &str,
        recipient_claim_handle: &str,
        claim_secret_preimage: &[u8],
    ) -> Vec<u8> {
        let device_certificate = issue_device_identity_certificate(
            local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "inviter-account".to_string(),
                device_id: "inviter-device".to_string(),
                device_binding_id: "inviter-device-binding".to_string(),
                device_identity_public_key: device_identity.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device certificate should issue");
        issue_signed_invite_envelope(
            device_identity,
            SignedInviteEnvelopeIssueRequest {
                envelope_id: envelope_id.to_string(),
                space_id: "space-a".to_string(),
                space_display_name: "Design Space".to_string(),
                inviter_display_name: Some("Owner".to_string()),
                role: "member".to_string(),
                accepted_epoch: 7,
                authority_event_id: "authority-event-a".to_string(),
                recipient_claim_handle: recipient_claim_handle.to_string(),
                issued_at_unix_ms: 1_697_494_400_000,
                expires_at_unix_ms: 1_700_086_400_000,
                inviter_account_id: "inviter-account".to_string(),
                inviter_participant_id: "inviter-participant".to_string(),
                inviter_device_id: "inviter-device".to_string(),
                inviter_device_binding_id: "inviter-device-binding".to_string(),
                nonce: vec![1, 2, 3, 4],
                claim_secret_commitment_sha256: claim_secret_commitment_sha256(
                    claim_secret_preimage,
                ),
                device_identity_certificate_bytes: device_certificate,
            },
        )
        .expect("signed invite should issue")
    }

    fn countersigned_assertion_fixture(
        local_root: &LocalRootSecret,
        facets_account_id: &str,
        clerk_subject_id: &str,
        authority_generation: u64,
        email: &str,
    ) -> AssertionFixture {
        let self_signed = issue_self_signed_identity_assertion(
            local_root,
            IdentityAssertionIssueRequest {
                facets_account_id: facets_account_id.to_string(),
                clerk_subject_id: clerk_subject_id.to_string(),
                authority_generation,
                issued_at_unix_ms: 1_700_000_000_000,
            },
        )
        .expect("self-signed assertion should issue");
        let digest = identity_assertion_digest_input(&self_signed).expect("digest should compute");
        let key = eddsa_key_fixture();
        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some(key.kid.clone());
        #[derive(serde::Serialize)]
        struct FixtureCounterJwtClaims<'a> {
            #[serde(flatten)]
            claims: ClerkCounterJwtClaims,
            exp: u64,
            azp: &'a str,
        }
        let token = encode(
            &header,
            &FixtureCounterJwtClaims {
                claims: ClerkCounterJwtClaims {
                    aud: FACETS_CLERK_COUNTER_JWT_AUDIENCE.to_string(),
                    schema: FACETS_CLERK_COUNTER_JWT_SCHEMA.to_string(),
                    binding_mode: FACETS_CLERK_COUNTER_JWT_BINDING_MODE.to_string(),
                    digest_suite: FACETS_IDENTITY_ASSERTION_DIGEST_SUITE.to_string(),
                    assertion_digest_sha256_base64url: digest.digest_sha256_base64url,
                    canonicalization_id: FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID.to_string(),
                    assertion_schema_version: FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
                    facets_account_id: facets_account_id.to_string(),
                    account_binding_public_key_sha256_base64url:
                        identity_assertion_account_binding_public_key_sha256_base64url(
                            &account_binding_public_key_bytes(local_root),
                        ),
                    invite_inbox_public_key_sha256_base64url:
                        identity_assertion_invite_inbox_public_key_sha256_base64url(
                            &crate::invite_inbox_public_key_bytes(local_root)
                                .expect("fixture invite inbox key"),
                        ),
                    authority_generation,
                    sub: clerk_subject_id.to_string(),
                    email: email.to_string(),
                    email_verified: Some(true),
                },
                exp: 4_102_444_800,
                azp: FIXTURE_COUNTER_JWT_AUTHORIZED_PARTY,
            },
            &EncodingKey::from_ed_der(key.pkcs8.as_slice()),
        )
        .expect("counter JWT should sign");
        let assertion = attach_clerk_countersignature_to_identity_assertion(
            local_root,
            &self_signed,
            ClerkCounterJwtField {
                format_tag: FACETS_CLERK_COUNTER_JWT_FORMAT_TAG.to_string(),
                issuer_url: key.issuer_url.clone(),
                jwks_url: format!("{}/.well-known/jwks.json", key.issuer_url),
                alg: "EdDSA".to_string(),
                kid: key.kid.clone(),
                issued_at_unix: 1_700_000_000,
                compact_jws_token: token,
                key_history_mode: "archived-jwks".to_string(),
                jwks_snapshot_sha256: key.jwks_snapshot_sha256.clone(),
                key_history_entry_id: key.entry_id.clone(),
            },
        )
        .expect("counter signature should attach");
        AssertionFixture {
            assertion_bytes: assertion,
            key_history: TestKeyHistory {
                entry_id: key.entry_id,
                issuer_url: key.issuer_url,
                kid: key.kid,
                jwks_snapshot_sha256: key.jwks_snapshot_sha256,
                jwk_json: key.jwk_json,
            },
        }
    }

    fn certified_key_package_fixture(
        local_root: &LocalRootSecret,
        account_id: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        authority_generation: u64,
    ) -> CertifiedKeyPackageFixture {
        let device_identity =
            generate_openmls_device_signing_key_pair().expect("device identity should generate");
        let leaf_signer =
            generate_openmls_device_signing_key_pair().expect("leaf signer should generate");
        let device_identity_public_key = device_identity.public_key().to_vec();
        let leaf_public_key = leaf_signer.public_key().to_vec();
        let device_cert = issue_device_identity_certificate(
            local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: account_id.to_string(),
                device_id: device_id.to_string(),
                device_binding_id: device_binding_id.to_string(),
                device_identity_public_key: device_identity_public_key.clone(),
                authority_generation,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device cert should issue");
        let leaf_cert = issue_mls_leaf_certificate(
            &device_identity,
            MlsLeafCertificateIssueRequest {
                device_identity_public_key,
                mls_leaf_signing_public_key: leaf_public_key.clone(),
                participant_id: participant_id.to_string(),
                authority_generation,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            },
        )
        .expect("leaf cert should issue");
        let key_package_bytes = generate_openmls_key_package_bytes_for_certified_device(
            participant_id,
            &leaf_signer,
            device_cert,
            leaf_cert,
        )
        .expect("certified key package should serialize");
        CertifiedKeyPackageFixture {
            device_identity,
            key_package_bytes,
            validation_context: FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: account_binding_public_key_bytes(local_root),
                expected_account_id: account_id.to_string(),
                expected_device_id: Some(device_id.to_string()),
                expected_device_binding_id: device_binding_id.to_string(),
                expected_participant_id: Some(participant_id.to_string()),
                expected_mls_leaf_signing_public_key: leaf_public_key,
                current_authority_generation: authority_generation,
            },
        }
    }

    struct EddsaKeyFixture {
        pkcs8: Vec<u8>,
        entry_id: String,
        issuer_url: String,
        kid: String,
        jwks_snapshot_sha256: String,
        jwk_json: Vec<u8>,
    }

    fn eddsa_key_fixture() -> EddsaKeyFixture {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("ed25519 key should generate");
        let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("ed25519 key should load");
        let kid = "transport-contract-test-kid".to_string();
        let jwk = serde_json::json!({
            "kty": "OKP",
            "crv": "Ed25519",
            "kid": kid,
            "alg": "EdDSA",
            "use": "sig",
            "x": URL_SAFE_NO_PAD.encode(key_pair.public_key().as_ref()),
        });
        let jwk_json = jwk.to_string().into_bytes();
        let jwks_snapshot = serde_json::json!({ "keys": [jwk] })
            .to_string()
            .into_bytes();
        EddsaKeyFixture {
            pkcs8: pkcs8.as_ref().to_vec(),
            entry_id: "transport-contract-key-history-entry".to_string(),
            issuer_url: "https://clerk.example".to_string(),
            kid,
            jwks_snapshot_sha256: clerk_jwks_snapshot_sha256_hex(&jwks_snapshot),
            jwk_json,
        }
    }

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        !needle.is_empty()
            && haystack
                .windows(needle.len())
                .any(|window| window == needle)
    }
}
