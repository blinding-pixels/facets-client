mod identity_assertion_diagnostic_causes;
use super::account_binding::RecoveryProofArtifactVerificationError;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use identity_assertion_diagnostic_causes::*;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::digest::{sha256, sha256_hex};
use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use super::account_binding::{
    account_binding_public_key_bytes, sign_account_binding_payload_bytes,
    verify_account_binding_payload_signature,
};
use crate::LocalRootSecret;

pub const FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION: u16 = 2;
pub const FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID: &str = "facets.identity-assertion.tls.v1";
pub const FACETS_CLERK_COUNTER_JWT_FORMAT_TAG: &str = "facets.clerk-counterjwt.v1";
pub const FACETS_CLERK_COUNTER_JWT_AUDIENCE: &str = "facets-identity-assertion";
pub const FACETS_CLERK_COUNTER_JWT_SCHEMA: &str = "facets.clerk-counterjwt.claims.v1";
pub const FACETS_CLERK_COUNTER_JWT_BINDING_MODE: &str =
    "self-signed-assertion-empty-countersignature-v1";
pub const FACETS_IDENTITY_ASSERTION_DIGEST_SUITE: &str = "sha256-base64url-nopad";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityAssertionVerificationError {
    IssueAssertionSerialize(crate::TlsCodecFailure),
    AuthorityAssertionDeserialize(crate::TlsCodecFailure),
    DigestAssertionDeserialize(crate::TlsCodecFailure),
    DigestAssertionSerialize(crate::TlsCodecFailure),
    AttachAssertionDeserialize(crate::TlsCodecFailure),
    AttachAssertionSerialize(crate::TlsCodecFailure),
    VerifyAssertionDeserialize(crate::TlsCodecFailure),
    IntegrityInputSerialize(crate::TlsCodecFailure),
    PayloadSerialize(crate::TlsCodecFailure),
    AuthorityAccountIdUtf8InvalidSequence,
    AuthorityAccountIdUtf8IncompleteSequence,
    VerifiedAccountIdUtf8InvalidSequence,
    VerifiedAccountIdUtf8IncompleteSequence,
    VerifiedSubjectIdUtf8InvalidSequence,
    VerifiedSubjectIdUtf8IncompleteSequence,
    ClaimSubjectUtf8InvalidSequence,
    ClaimSubjectUtf8IncompleteSequence,
    ClaimAccountIdUtf8InvalidSequence,
    ClaimAccountIdUtf8IncompleteSequence,
    CanonicalizationUtf8InvalidSequence,
    CanonicalizationUtf8IncompleteSequence,
    CounterFieldFormatTagUtf8InvalidSequence,
    CounterFieldFormatTagUtf8IncompleteSequence,
    CounterFieldIssuerUrlUtf8InvalidSequence,
    CounterFieldIssuerUrlUtf8IncompleteSequence,
    CounterFieldJwksUrlUtf8InvalidSequence,
    CounterFieldJwksUrlUtf8IncompleteSequence,
    CounterFieldAlgorithmUtf8InvalidSequence,
    CounterFieldAlgorithmUtf8IncompleteSequence,
    CounterFieldKidUtf8InvalidSequence,
    CounterFieldKidUtf8IncompleteSequence,
    CounterFieldCompactTokenUtf8InvalidSequence,
    CounterFieldCompactTokenUtf8IncompleteSequence,
    CounterFieldKeyHistoryModeUtf8InvalidSequence,
    CounterFieldKeyHistoryModeUtf8IncompleteSequence,
    CounterFieldSnapshotDigestUtf8InvalidSequence,
    CounterFieldSnapshotDigestUtf8IncompleteSequence,
    CounterFieldHistoryEntryIdUtf8InvalidSequence,
    CounterFieldHistoryEntryIdUtf8IncompleteSequence,
    VerifyCounterHeaderInvalidToken,
    VerifyCounterHeaderInvalidSignature,
    VerifyCounterHeaderInvalidEcdsaKey,
    VerifyCounterHeaderInvalidEddsaKey,
    VerifyCounterHeaderInvalidRsaKey,
    VerifyCounterHeaderRsaFailedSigning,
    VerifyCounterHeaderSigning,
    VerifyCounterHeaderInvalidAlgorithmName,
    VerifyCounterHeaderInvalidKeyFormat,
    VerifyCounterHeaderMissingRequiredClaim,
    VerifyCounterHeaderInvalidClaimFormat,
    VerifyCounterHeaderExpiredSignature,
    VerifyCounterHeaderInvalidIssuer,
    VerifyCounterHeaderInvalidAudience,
    VerifyCounterHeaderInvalidSubject,
    VerifyCounterHeaderImmatureSignature,
    VerifyCounterHeaderInvalidAlgorithm,
    VerifyCounterHeaderMissingAlgorithm,
    VerifyCounterHeaderProvider,
    VerifyCounterHeaderBase64InvalidByte,
    VerifyCounterHeaderBase64InvalidLength,
    VerifyCounterHeaderBase64InvalidLastSymbol,
    VerifyCounterHeaderBase64InvalidPadding,
    VerifyCounterHeaderJsonIo,
    VerifyCounterHeaderJsonSyntax,
    VerifyCounterHeaderJsonData,
    VerifyCounterHeaderJsonEof,
    VerifyCounterHeaderUtf8InvalidSequence,
    VerifyCounterHeaderUtf8IncompleteSequence,
    VerifyCounterHeaderUnknownKind,
    VerifyCounterDecodingKeyInvalidToken,
    VerifyCounterDecodingKeyInvalidSignature,
    VerifyCounterDecodingKeyInvalidEcdsaKey,
    VerifyCounterDecodingKeyInvalidEddsaKey,
    VerifyCounterDecodingKeyInvalidRsaKey,
    VerifyCounterDecodingKeyRsaFailedSigning,
    VerifyCounterDecodingKeySigning,
    VerifyCounterDecodingKeyInvalidAlgorithmName,
    VerifyCounterDecodingKeyInvalidKeyFormat,
    VerifyCounterDecodingKeyMissingRequiredClaim,
    VerifyCounterDecodingKeyInvalidClaimFormat,
    VerifyCounterDecodingKeyExpiredSignature,
    VerifyCounterDecodingKeyInvalidIssuer,
    VerifyCounterDecodingKeyInvalidAudience,
    VerifyCounterDecodingKeyInvalidSubject,
    VerifyCounterDecodingKeyImmatureSignature,
    VerifyCounterDecodingKeyInvalidAlgorithm,
    VerifyCounterDecodingKeyMissingAlgorithm,
    VerifyCounterDecodingKeyProvider,
    VerifyCounterDecodingKeyBase64InvalidByte,
    VerifyCounterDecodingKeyBase64InvalidLength,
    VerifyCounterDecodingKeyBase64InvalidLastSymbol,
    VerifyCounterDecodingKeyBase64InvalidPadding,
    VerifyCounterDecodingKeyJsonIo,
    VerifyCounterDecodingKeyJsonSyntax,
    VerifyCounterDecodingKeyJsonData,
    VerifyCounterDecodingKeyJsonEof,
    VerifyCounterDecodingKeyUtf8InvalidSequence,
    VerifyCounterDecodingKeyUtf8IncompleteSequence,
    VerifyCounterDecodingKeyUnknownKind,
    CounterFieldHeaderInvalidToken,
    CounterFieldHeaderInvalidSignature,
    CounterFieldHeaderInvalidEcdsaKey,
    CounterFieldHeaderInvalidEddsaKey,
    CounterFieldHeaderInvalidRsaKey,
    CounterFieldHeaderRsaFailedSigning,
    CounterFieldHeaderSigning,
    CounterFieldHeaderInvalidAlgorithmName,
    CounterFieldHeaderInvalidKeyFormat,
    CounterFieldHeaderMissingRequiredClaim,
    CounterFieldHeaderInvalidClaimFormat,
    CounterFieldHeaderExpiredSignature,
    CounterFieldHeaderInvalidIssuer,
    CounterFieldHeaderInvalidAudience,
    CounterFieldHeaderInvalidSubject,
    CounterFieldHeaderImmatureSignature,
    CounterFieldHeaderInvalidAlgorithm,
    CounterFieldHeaderMissingAlgorithm,
    CounterFieldHeaderProvider,
    CounterFieldHeaderBase64InvalidByte,
    CounterFieldHeaderBase64InvalidLength,
    CounterFieldHeaderBase64InvalidLastSymbol,
    CounterFieldHeaderBase64InvalidPadding,
    CounterFieldHeaderJsonIo,
    CounterFieldHeaderJsonSyntax,
    CounterFieldHeaderJsonData,
    CounterFieldHeaderJsonEof,
    CounterFieldHeaderUtf8InvalidSequence,
    CounterFieldHeaderUtf8IncompleteSequence,
    CounterFieldHeaderUnknownKind,
    VerifyCounterTokenInvalidToken,
    VerifyCounterTokenInvalidSignature,
    VerifyCounterTokenInvalidEcdsaKey,
    VerifyCounterTokenInvalidEddsaKey,
    VerifyCounterTokenInvalidRsaKey,
    VerifyCounterTokenRsaFailedSigning,
    VerifyCounterTokenSigning,
    VerifyCounterTokenInvalidAlgorithmName,
    VerifyCounterTokenInvalidKeyFormat,
    VerifyCounterTokenMissingRequiredClaim,
    VerifyCounterTokenInvalidClaimFormat,
    VerifyCounterTokenExpiredSignature,
    VerifyCounterTokenInvalidIssuer,
    VerifyCounterTokenInvalidAudience,
    VerifyCounterTokenInvalidSubject,
    VerifyCounterTokenImmatureSignature,
    VerifyCounterTokenInvalidAlgorithm,
    VerifyCounterTokenMissingAlgorithm,
    VerifyCounterTokenProvider,
    VerifyCounterTokenBase64InvalidByte,
    VerifyCounterTokenBase64InvalidLength,
    VerifyCounterTokenBase64InvalidLastSymbol,
    VerifyCounterTokenBase64InvalidPadding,
    VerifyCounterTokenJsonIo,
    VerifyCounterTokenJsonSyntax,
    VerifyCounterTokenJsonData,
    VerifyCounterTokenJsonEof,
    VerifyCounterTokenUtf8InvalidSequence,
    VerifyCounterTokenUtf8IncompleteSequence,
    VerifyCounterTokenUnknownKind,
    VerifyCounterJwkJsonIo,
    VerifyCounterJwkJsonSyntax,
    VerifyCounterJwkJsonData,
    VerifyCounterJwkJsonEof,
    CompactClaimsJsonIo,
    CompactClaimsJsonSyntax,
    CompactClaimsJsonData,
    CompactClaimsJsonEof,
    RegisteredClaimsJsonIo,
    RegisteredClaimsJsonSyntax,
    RegisteredClaimsJsonData,
    RegisteredClaimsJsonEof,
    CompactClaimsBase64InvalidByte,
    CompactClaimsBase64InvalidLength,
    CompactClaimsBase64InvalidLastSymbol,
    CompactClaimsBase64InvalidPadding,
    RegisteredClaimsBase64InvalidByte,
    RegisteredClaimsBase64InvalidLength,
    RegisteredClaimsBase64InvalidLastSymbol,
    RegisteredClaimsBase64InvalidPadding,
    IssueRequestInvalid,
    AuthorityGenerationInvalid,
    PayloadFieldsInvalid,
    VersionPrefixTruncated,
    VerifyCounterHeaderKidMismatch,
    VerifyCounterHeaderAlgorithmMismatch,
    CounterSigningKeyUnavailable,
    CounterAlgorithmUnsupported,
    CompactClaimsSegmentsInvalid,
    RegisteredClaimsSegmentsInvalid,
    CounterIssuerInvalid,
    CounterFieldKidMissing,
    CounterFieldAlgorithmUnsupported,
    CounterFieldIssuedAtInvalid,
    JwtEmailMissing,
    SelfSignatureVerification(RecoveryProofArtifactVerificationError),
    IntegritySignatureVerification(RecoveryProofArtifactVerificationError),
    UnsupportedSchemaVersion,
    UnsupportedCanonicalization,
    MalformedEncoding,
    SelfSignatureInvalid,
    CountersignatureMissing,
    JwsVerificationFailed,
    KeyHistoryUnavailable,
    JwksSnapshotSha256Mismatch,
    JwtAudienceOrSchemaInvalid,
    JwtDigestMismatch,
    JwtSubjectMismatch,
    JwtBodyClaimMismatch,
    VerifiedEmailUnavailable,
    CounterJwtUnauthorizedParty,
    StaleGeneration,
}

impl From<crate::InviteInboxCryptoError> for IdentityAssertionVerificationError {
    fn from(_: crate::InviteInboxCryptoError) -> Self {
        Self::IssueRequestInvalid
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityAssertionIssueRequest {
    pub facets_account_id: String,
    pub clerk_subject_id: String,
    pub authority_generation: u64,
    pub issued_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClerkCounterJwtField {
    pub format_tag: String,
    pub issuer_url: String,
    pub jwks_url: String,
    pub alg: String,
    pub kid: String,
    pub issued_at_unix: u64,
    pub compact_jws_token: String,
    pub key_history_mode: String,
    pub jwks_snapshot_sha256: String,
    pub key_history_entry_id: String,
}

impl fmt::Debug for ClerkCounterJwtField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClerkCounterJwtField")
            .field("format_tag", &self.format_tag)
            .field("issuer_url", &self.issuer_url)
            .field("jwks_url", &self.jwks_url)
            .field("alg", &self.alg)
            .field("kid", &self.kid)
            .field("issued_at_unix", &self.issued_at_unix)
            .field(
                "compact_jws_token",
                &format_args!("<redacted:{}>", self.compact_jws_token.len()),
            )
            .field("key_history_mode", &self.key_history_mode)
            .field("jwks_snapshot_sha256", &self.jwks_snapshot_sha256)
            .field("key_history_entry_id", &self.key_history_entry_id)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityAssertionDigestInput {
    pub digest_input_bytes: Vec<u8>,
    pub digest_sha256_base64url: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedIdentityAssertion {
    pub facets_account_id: String,
    pub clerk_subject_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub invite_inbox_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub verified_email: String,
    pub assertion_digest_sha256_base64url: String,
}

impl fmt::Debug for VerifiedIdentityAssertion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedIdentityAssertion")
            .field("facets_account_id", &self.facets_account_id)
            .field("clerk_subject_id", &"<redacted>")
            .field(
                "account_binding_public_key",
                &format_args!("<redacted:{}>", self.account_binding_public_key.len()),
            )
            .field(
                "invite_inbox_public_key",
                &format_args!("<public-key:{}>", self.invite_inbox_public_key.len()),
            )
            .field("authority_generation", &self.authority_generation)
            .field("verified_email", &"<redacted>")
            .field(
                "assertion_digest_sha256_base64url",
                &self.assertion_digest_sha256_base64url,
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedClerkCounterJwtJwk {
    pub key_history_entry_id: String,
    pub jwks_snapshot_sha256: String,
    pub jwk_json: Vec<u8>,
}

pub trait ClerkCounterJwtAuthorizedParty {
    fn permits(&self, authorized_party: &str) -> bool;
}

pub trait ClerkCounterJwtKeyHistory {
    fn lookup_jwks_by_issuer_and_kid(
        &self,
        issuer_url: &str,
        kid: &str,
    ) -> Result<Vec<ArchivedClerkCounterJwtJwk>, IdentityAssertionVerificationError>;

    fn verify_jwks_snapshot_sha256(
        &self,
        entry_id: &str,
        jwks_snapshot_sha256: &str,
    ) -> Result<bool, IdentityAssertionVerificationError>;
}

#[derive(Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct ClerkCounterJwtFieldV1 {
    format_tag: VLBytes,
    issuer_url: VLBytes,
    jwks_url: VLBytes,
    alg: VLBytes,
    kid: VLBytes,
    issued_at_unix: u64,
    compact_jws_token: VLBytes,
    key_history_mode: VLBytes,
    jwks_snapshot_sha256: VLBytes,
    key_history_entry_id: VLBytes,
}

impl fmt::Debug for ClerkCounterJwtFieldV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClerkCounterJwtFieldV1")
            .field("format_tag", &self.format_tag)
            .field("issuer_url", &self.issuer_url)
            .field("jwks_url", &self.jwks_url)
            .field("alg", &self.alg)
            .field("kid", &self.kid)
            .field("issued_at_unix", &self.issued_at_unix)
            .field(
                "compact_jws_token",
                &format_args!("<redacted:{}>", self.compact_jws_token.as_slice().len()),
            )
            .field("key_history_mode", &self.key_history_mode)
            .field("jwks_snapshot_sha256", &self.jwks_snapshot_sha256)
            .field("key_history_entry_id", &self.key_history_entry_id)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct IdentityAssertionPayloadV2 {
    schema_version: u16,
    canonicalization_id: VLBytes,
    facets_account_id: VLBytes,
    clerk_subject_id: VLBytes,
    account_binding_public_key: VLBytes,
    invite_inbox_public_key: VLBytes,
    authority_generation: u64,
    issued_at_unix_ms: u64,
    countersignature: ClerkCounterJwtFieldV1,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct IdentityAssertionV2 {
    schema_version: u16,
    payload: IdentityAssertionPayloadV2,
    empty_countersignature_self_signature: VLBytes,
    countersigned_payload_integrity_signature: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct IdentityAssertionIntegrityInputV2 {
    schema_version: u16,
    payload: IdentityAssertionPayloadV2,
    empty_countersignature_self_signature: VLBytes,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClerkCounterJwtClaims {
    pub aud: String,
    pub schema: String,
    pub binding_mode: String,
    pub digest_suite: String,
    pub assertion_digest_sha256_base64url: String,
    pub canonicalization_id: String,
    pub assertion_schema_version: u16,
    pub facets_account_id: String,
    pub account_binding_public_key_sha256_base64url: String,
    pub invite_inbox_public_key_sha256_base64url: String,
    pub authority_generation: u64,
    pub sub: String,
    pub email: String,
    pub email_verified: Option<bool>,
}

impl fmt::Debug for ClerkCounterJwtClaims {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClerkCounterJwtClaims")
            .field("aud", &self.aud)
            .field("schema", &self.schema)
            .field("binding_mode", &self.binding_mode)
            .field("digest_suite", &self.digest_suite)
            .field(
                "assertion_digest_sha256_base64url",
                &self.assertion_digest_sha256_base64url,
            )
            .field("canonicalization_id", &self.canonicalization_id)
            .field("assertion_schema_version", &self.assertion_schema_version)
            .field("facets_account_id", &self.facets_account_id)
            .field(
                "account_binding_public_key_sha256_base64url",
                &self.account_binding_public_key_sha256_base64url,
            )
            .field(
                "invite_inbox_public_key_sha256_base64url",
                &self.invite_inbox_public_key_sha256_base64url,
            )
            .field("authority_generation", &self.authority_generation)
            .field("sub", &"<redacted>")
            .field("email", &"<redacted>")
            .field("email_verified", &self.email_verified)
            .finish()
    }
}

pub fn issue_self_signed_identity_assertion(
    local_root: &LocalRootSecret,
    request: IdentityAssertionIssueRequest,
) -> Result<Vec<u8>, IdentityAssertionVerificationError> {
    if request.facets_account_id.trim().is_empty()
        || request.clerk_subject_id.trim().is_empty()
        || request.authority_generation == 0
        || request.issued_at_unix_ms == 0
    {
        return Err(IdentityAssertionVerificationError::IssueRequestInvalid);
    }
    let invite_inbox_public_key = crate::invite_inbox_public_key_bytes(local_root)?;
    let payload = IdentityAssertionPayloadV2 {
        schema_version: FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
        canonicalization_id: FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID
            .as_bytes()
            .to_vec()
            .into(),
        facets_account_id: request.facets_account_id.into_bytes().into(),
        clerk_subject_id: request.clerk_subject_id.into_bytes().into(),
        account_binding_public_key: account_binding_public_key_bytes(local_root).into(),
        invite_inbox_public_key: invite_inbox_public_key.into(),
        authority_generation: request.authority_generation,
        issued_at_unix_ms: request.issued_at_unix_ms,
        countersignature: empty_countersignature_field(),
    };
    let payload_bytes = payload_bytes(&payload)?;
    let signature = sign_account_binding_payload_bytes(local_root, &payload_bytes);
    IdentityAssertionV2 {
        schema_version: FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
        payload,
        empty_countersignature_self_signature: signature.clone().into(),
        countersigned_payload_integrity_signature: signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| IdentityAssertionVerificationError::IssueAssertionSerialize(error.into()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfSignedIdentityAssertionAuthority {
    pub facets_account_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub authority_generation: u64,
}

pub fn self_signed_identity_assertion_authority(
    assertion_bytes: &[u8],
) -> Result<SelfSignedIdentityAssertionAuthority, IdentityAssertionVerificationError> {
    ensure_assertion_version_prefix(assertion_bytes)?;
    let assertion =
        decode_tls_exact_bytes::<IdentityAssertionV2>(assertion_bytes).map_err(|error| {
            IdentityAssertionVerificationError::AuthorityAssertionDeserialize(error.into())
        })?;
    validate_schema_and_canonicalization(&assertion.payload)?;
    let mut empty_payload = assertion.payload.clone();
    empty_payload.countersignature = empty_countersignature_field();
    verify_self_signature(
        &empty_payload,
        assertion.empty_countersignature_self_signature.as_slice(),
    )?;
    if assertion.payload.authority_generation == 0 {
        return Err(IdentityAssertionVerificationError::AuthorityGenerationInvalid);
    }
    Ok(SelfSignedIdentityAssertionAuthority {
        facets_account_id: String::from_utf8(
            assertion.payload.facets_account_id.as_slice().to_vec(),
        )
        .map_err(authority_account_id_utf8_failure)?,
        account_binding_public_key: assertion
            .payload
            .account_binding_public_key
            .as_slice()
            .to_vec(),
        authority_generation: assertion.payload.authority_generation,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveredAuthorityGenerationRefusal {
    Unverifiable(IdentityAssertionVerificationError),
    AnotherAccount,
    AnotherAccountKey,
    Exhausted,
}

pub fn recovered_account_authority_generation(
    published_assertion_bytes: &[u8],
    facets_account_id: &str,
    account_binding_public_key: &[u8],
) -> Result<u64, RecoveredAuthorityGenerationRefusal> {
    let published = self_signed_identity_assertion_authority(published_assertion_bytes)
        .map_err(RecoveredAuthorityGenerationRefusal::Unverifiable)?;
    if published.facets_account_id != facets_account_id {
        return Err(RecoveredAuthorityGenerationRefusal::AnotherAccount);
    }
    if published.account_binding_public_key != account_binding_public_key {
        return Err(RecoveredAuthorityGenerationRefusal::AnotherAccountKey);
    }
    published
        .authority_generation
        .checked_add(1)
        .ok_or(RecoveredAuthorityGenerationRefusal::Exhausted)
}

pub fn identity_assertion_digest_input(
    assertion_bytes: &[u8],
) -> Result<IdentityAssertionDigestInput, IdentityAssertionVerificationError> {
    ensure_assertion_version_prefix(assertion_bytes)?;
    let assertion =
        decode_tls_exact_bytes::<IdentityAssertionV2>(assertion_bytes).map_err(|error| {
            IdentityAssertionVerificationError::DigestAssertionDeserialize(error.into())
        })?;
    validate_schema_and_canonicalization(&assertion.payload)?;
    let mut digest_payload = assertion.payload.clone();
    digest_payload.countersignature = empty_countersignature_field();
    let digest_assertion = IdentityAssertionV2 {
        schema_version: FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
        payload: digest_payload,
        empty_countersignature_self_signature: assertion.empty_countersignature_self_signature,
        countersigned_payload_integrity_signature: Vec::new().into(),
    };
    let digest_input_bytes = digest_assertion.tls_serialize_detached().map_err(|error| {
        IdentityAssertionVerificationError::DigestAssertionSerialize(error.into())
    })?;
    let digest_sha256_base64url = URL_SAFE_NO_PAD.encode(sha256(&digest_input_bytes));
    Ok(IdentityAssertionDigestInput {
        digest_input_bytes,
        digest_sha256_base64url,
    })
}

pub fn attach_clerk_countersignature_to_identity_assertion(
    local_root: &LocalRootSecret,
    assertion_bytes: &[u8],
    countersignature: ClerkCounterJwtField,
) -> Result<Vec<u8>, IdentityAssertionVerificationError> {
    ensure_assertion_version_prefix(assertion_bytes)?;
    let mut assertion =
        decode_tls_exact_bytes::<IdentityAssertionV2>(assertion_bytes).map_err(|error| {
            IdentityAssertionVerificationError::AttachAssertionDeserialize(error.into())
        })?;
    validate_schema_and_canonicalization(&assertion.payload)?;
    let mut empty_payload = assertion.payload.clone();
    empty_payload.countersignature = empty_countersignature_field();
    verify_self_signature(
        &empty_payload,
        assertion.empty_countersignature_self_signature.as_slice(),
    )?;
    assertion.payload.countersignature = countersignature.into();
    let final_payload_bytes = integrity_signature_bytes(&assertion)?;
    assertion.countersigned_payload_integrity_signature =
        sign_account_binding_payload_bytes(local_root, &final_payload_bytes).into();
    assertion
        .tls_serialize_detached()
        .map_err(|error| IdentityAssertionVerificationError::AttachAssertionSerialize(error.into()))
}

pub fn verify_countersigned_identity_assertion(
    assertion_bytes: &[u8],
    key_history: &impl ClerkCounterJwtKeyHistory,
    authorized_party: &impl ClerkCounterJwtAuthorizedParty,
    existing_pin_generation: Option<u64>,
) -> Result<VerifiedIdentityAssertion, IdentityAssertionVerificationError> {
    ensure_assertion_version_prefix(assertion_bytes)?;
    let assertion =
        decode_tls_exact_bytes::<IdentityAssertionV2>(assertion_bytes).map_err(|error| {
            IdentityAssertionVerificationError::VerifyAssertionDeserialize(error.into())
        })?;
    validate_schema_and_canonicalization(&assertion.payload)?;

    let mut empty_payload = assertion.payload.clone();
    empty_payload.countersignature = empty_countersignature_field();
    verify_self_signature(
        &empty_payload,
        assertion.empty_countersignature_self_signature.as_slice(),
    )?;
    verify_integrity_signature(
        &assertion,
        assertion
            .countersigned_payload_integrity_signature
            .as_slice(),
    )?;

    let countersignature = field_to_public(&assertion.payload.countersignature)?;
    validate_countersignature_field(&countersignature)?;
    let token_claims = verify_counter_jwt(&countersignature, key_history)?;
    validate_counter_jwt_authorized_party(token_claims.azp.as_deref(), authorized_party)?;
    let claims = &token_claims.facets;
    let digest_input = identity_assertion_digest_input(assertion_bytes)?;
    validate_counter_jwt_claims(
        &assertion.payload,
        claims,
        &digest_input.digest_sha256_base64url,
    )?;
    if let Some(pin_generation) = existing_pin_generation {
        if assertion.payload.authority_generation < pin_generation {
            return Err(IdentityAssertionVerificationError::StaleGeneration);
        }
    }
    Ok(VerifiedIdentityAssertion {
        facets_account_id: bytes_to_string(
            assertion.payload.facets_account_id.as_slice(),
            verified_account_id_utf8_failure,
        )?,
        clerk_subject_id: bytes_to_string(
            assertion.payload.clerk_subject_id.as_slice(),
            verified_subject_id_utf8_failure,
        )?,
        account_binding_public_key: assertion
            .payload
            .account_binding_public_key
            .as_slice()
            .to_vec(),
        invite_inbox_public_key: assertion
            .payload
            .invite_inbox_public_key
            .as_slice()
            .to_vec(),
        authority_generation: assertion.payload.authority_generation,
        verified_email: token_claims.facets.email,
        assertion_digest_sha256_base64url: token_claims.facets.assertion_digest_sha256_base64url,
    })
}

pub fn identity_assertion_empty_countersignature_digest_definition() -> &'static str {
    "Digest input is IdentityAssertionV2 TLS bytes with payload.countersignature set to the all-empty facets.clerk-counterjwt.v1 slot, empty_countersignature_self_signature preserved, and countersigned_payload_integrity_signature set to an empty VLBytes field."
}

#[derive(Deserialize)]
struct ClerkCounterJwtTokenClaims {
    #[serde(flatten)]
    facets: ClerkCounterJwtClaims,
    azp: Option<String>,
}

fn verify_counter_jwt(
    countersignature: &ClerkCounterJwtField,
    key_history: &impl ClerkCounterJwtKeyHistory,
) -> Result<ClerkCounterJwtTokenClaims, IdentityAssertionVerificationError> {
    let header = decode_header(&countersignature.compact_jws_token).map_err(|error| {
        IdentityAssertionVerificationError::VERIFY_COUNTER_HEADER_FAILURES.failure(&error)
    })?;
    if header.kid.as_deref() != Some(countersignature.kid.as_str()) {
        return Err(IdentityAssertionVerificationError::VerifyCounterHeaderKidMismatch);
    }
    let algorithm = algorithm_from_str(&countersignature.alg)?;
    if header.alg != algorithm {
        return Err(IdentityAssertionVerificationError::VerifyCounterHeaderAlgorithmMismatch);
    }
    let candidates = key_history
        .lookup_jwks_by_issuer_and_kid(&countersignature.issuer_url, &countersignature.kid)?;
    let mut snapshot_mismatch_seen = false;
    for candidate in candidates {
        if candidate.key_history_entry_id != countersignature.key_history_entry_id {
            continue;
        }
        if candidate.jwks_snapshot_sha256 != countersignature.jwks_snapshot_sha256
            || !key_history.verify_jwks_snapshot_sha256(
                &candidate.key_history_entry_id,
                &countersignature.jwks_snapshot_sha256,
            )?
        {
            snapshot_mismatch_seen = true;
            continue;
        }
        let jwk: jsonwebtoken::jwk::Jwk =
            serde_json::from_slice(&candidate.jwk_json).map_err(|error| {
                IdentityAssertionVerificationError::VERIFY_COUNTER_JWK_JSON_FAILURES.failure(&error)
            })?;
        let decoding_key = DecodingKey::from_jwk(&jwk).map_err(|error| {
            IdentityAssertionVerificationError::VERIFY_COUNTER_DECODING_KEY_FAILURES.failure(&error)
        })?;
        let mut validation = Validation::new(algorithm);
        validation.validate_exp = false;
        validation.validate_nbf = false;
        validation.validate_aud = false;
        validation.required_spec_claims.clear();
        return decode::<ClerkCounterJwtTokenClaims>(
            &countersignature.compact_jws_token,
            &decoding_key,
            &validation,
        )
        .map(|data| data.claims)
        .map_err(|error| {
            IdentityAssertionVerificationError::VERIFY_COUNTER_TOKEN_FAILURES.failure(&error)
        });
    }
    if snapshot_mismatch_seen {
        Err(IdentityAssertionVerificationError::JwksSnapshotSha256Mismatch)
    } else {
        Err(IdentityAssertionVerificationError::CounterSigningKeyUnavailable)
    }
}

fn validate_counter_jwt_authorized_party(
    authorized_party_claim: Option<&str>,
    authorized_party: &impl ClerkCounterJwtAuthorizedParty,
) -> Result<(), IdentityAssertionVerificationError> {
    match authorized_party_claim {
        Some(claim) if authorized_party.permits(claim) => Ok(()),
        _ => Err(IdentityAssertionVerificationError::CounterJwtUnauthorizedParty),
    }
}

fn validate_counter_jwt_claims(
    payload: &IdentityAssertionPayloadV2,
    claims: &ClerkCounterJwtClaims,
    expected_digest_sha256_base64url: &str,
) -> Result<(), IdentityAssertionVerificationError> {
    if claims.aud != FACETS_CLERK_COUNTER_JWT_AUDIENCE
        || claims.schema != FACETS_CLERK_COUNTER_JWT_SCHEMA
        || claims.binding_mode != FACETS_CLERK_COUNTER_JWT_BINDING_MODE
        || claims.digest_suite != FACETS_IDENTITY_ASSERTION_DIGEST_SUITE
        || claims.canonicalization_id != FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID
        || claims.assertion_schema_version != FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION
    {
        return Err(IdentityAssertionVerificationError::JwtAudienceOrSchemaInvalid);
    }
    if claims.assertion_digest_sha256_base64url != expected_digest_sha256_base64url {
        return Err(IdentityAssertionVerificationError::JwtDigestMismatch);
    }
    if claims.sub
        != bytes_to_string(
            payload.clerk_subject_id.as_slice(),
            claim_subject_utf8_failure,
        )?
    {
        return Err(IdentityAssertionVerificationError::JwtSubjectMismatch);
    }
    if claims.facets_account_id
        != bytes_to_string(
            payload.facets_account_id.as_slice(),
            claim_account_id_utf8_failure,
        )?
        || claims.account_binding_public_key_sha256_base64url
            != identity_assertion_account_binding_public_key_sha256_base64url(
                payload.account_binding_public_key.as_slice(),
            )
        || claims.invite_inbox_public_key_sha256_base64url
            != identity_assertion_invite_inbox_public_key_sha256_base64url(
                payload.invite_inbox_public_key.as_slice(),
            )
        || claims.authority_generation != payload.authority_generation
    {
        return Err(IdentityAssertionVerificationError::JwtBodyClaimMismatch);
    }
    if claims.email.trim().is_empty() {
        return Err(IdentityAssertionVerificationError::JwtEmailMissing);
    }
    if claims.email_verified != Some(true) {
        return Err(IdentityAssertionVerificationError::VerifiedEmailUnavailable);
    }
    Ok(())
}

fn validate_countersignature_field(
    countersignature: &ClerkCounterJwtField,
) -> Result<(), IdentityAssertionVerificationError> {
    if countersignature.format_tag != FACETS_CLERK_COUNTER_JWT_FORMAT_TAG
        || countersignature.issuer_url.trim().is_empty()
        || countersignature.jwks_url.trim().is_empty()
        || countersignature.alg.trim().is_empty()
        || countersignature.kid.trim().is_empty()
        || countersignature.issued_at_unix == 0
        || countersignature.compact_jws_token.trim().is_empty()
        || countersignature.key_history_mode != "archived-jwks"
        || countersignature.jwks_snapshot_sha256.trim().is_empty()
        || countersignature.key_history_entry_id.trim().is_empty()
    {
        return Err(IdentityAssertionVerificationError::CountersignatureMissing);
    }
    Ok(())
}

fn verify_self_signature(
    payload: &IdentityAssertionPayloadV2,
    signature: &[u8],
) -> Result<(), IdentityAssertionVerificationError> {
    let public_key = payload.account_binding_public_key.as_slice();
    let payload_bytes = payload_bytes(payload)?;
    verify_account_binding_payload_signature(public_key, &payload_bytes, signature)
        .map_err(IdentityAssertionVerificationError::SelfSignatureVerification)
}

fn verify_integrity_signature(
    assertion: &IdentityAssertionV2,
    signature: &[u8],
) -> Result<(), IdentityAssertionVerificationError> {
    let public_key = assertion.payload.account_binding_public_key.as_slice();
    let signed_bytes = integrity_signature_bytes(assertion)?;
    verify_account_binding_payload_signature(public_key, &signed_bytes, signature)
        .map_err(IdentityAssertionVerificationError::IntegritySignatureVerification)
}

fn integrity_signature_bytes(
    assertion: &IdentityAssertionV2,
) -> Result<Vec<u8>, IdentityAssertionVerificationError> {
    IdentityAssertionIntegrityInputV2 {
        schema_version: FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
        payload: assertion.payload.clone(),
        empty_countersignature_self_signature: assertion
            .empty_countersignature_self_signature
            .clone(),
    }
    .tls_serialize_detached()
    .map_err(|error| IdentityAssertionVerificationError::IntegrityInputSerialize(error.into()))
}

fn validate_schema_and_canonicalization(
    payload: &IdentityAssertionPayloadV2,
) -> Result<(), IdentityAssertionVerificationError> {
    if payload.schema_version != FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION {
        return Err(IdentityAssertionVerificationError::UnsupportedSchemaVersion);
    }
    if bytes_to_string(
        payload.canonicalization_id.as_slice(),
        canonicalization_utf8_failure,
    )? != FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID
    {
        return Err(IdentityAssertionVerificationError::UnsupportedCanonicalization);
    }
    if payload.facets_account_id.as_slice().is_empty()
        || payload.clerk_subject_id.as_slice().is_empty()
        || payload.account_binding_public_key.as_slice().is_empty()
        || payload.invite_inbox_public_key.as_slice().len()
            != crate::mls::openmls_group_state::FACETS_HPKE_PUBLIC_KEY_BYTES
        || payload.authority_generation == 0
        || payload.issued_at_unix_ms == 0
    {
        return Err(IdentityAssertionVerificationError::PayloadFieldsInvalid);
    }
    Ok(())
}

fn ensure_assertion_version_prefix(
    assertion_bytes: &[u8],
) -> Result<(), IdentityAssertionVerificationError> {
    if assertion_bytes.len() < 2 {
        return Err(IdentityAssertionVerificationError::VersionPrefixTruncated);
    }
    let version = u16::from_be_bytes([assertion_bytes[0], assertion_bytes[1]]);
    if version != FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION {
        return Err(IdentityAssertionVerificationError::UnsupportedSchemaVersion);
    }
    Ok(())
}

fn payload_bytes(
    payload: &IdentityAssertionPayloadV2,
) -> Result<Vec<u8>, IdentityAssertionVerificationError> {
    payload
        .tls_serialize_detached()
        .map_err(|error| IdentityAssertionVerificationError::PayloadSerialize(error.into()))
}

fn empty_countersignature_field() -> ClerkCounterJwtFieldV1 {
    ClerkCounterJwtFieldV1 {
        format_tag: Vec::new().into(),
        issuer_url: Vec::new().into(),
        jwks_url: Vec::new().into(),
        alg: Vec::new().into(),
        kid: Vec::new().into(),
        issued_at_unix: 0,
        compact_jws_token: Vec::new().into(),
        key_history_mode: Vec::new().into(),
        jwks_snapshot_sha256: Vec::new().into(),
        key_history_entry_id: Vec::new().into(),
    }
}

impl From<ClerkCounterJwtField> for ClerkCounterJwtFieldV1 {
    fn from(value: ClerkCounterJwtField) -> Self {
        Self {
            format_tag: value.format_tag.into_bytes().into(),
            issuer_url: value.issuer_url.into_bytes().into(),
            jwks_url: value.jwks_url.into_bytes().into(),
            alg: value.alg.into_bytes().into(),
            kid: value.kid.into_bytes().into(),
            issued_at_unix: value.issued_at_unix,
            compact_jws_token: value.compact_jws_token.into_bytes().into(),
            key_history_mode: value.key_history_mode.into_bytes().into(),
            jwks_snapshot_sha256: value.jwks_snapshot_sha256.into_bytes().into(),
            key_history_entry_id: value.key_history_entry_id.into_bytes().into(),
        }
    }
}

fn field_to_public(
    value: &ClerkCounterJwtFieldV1,
) -> Result<ClerkCounterJwtField, IdentityAssertionVerificationError> {
    Ok(ClerkCounterJwtField {
        format_tag: bytes_to_string(
            value.format_tag.as_slice(),
            counter_field_format_tag_utf8_failure,
        )?,
        issuer_url: bytes_to_string(
            value.issuer_url.as_slice(),
            counter_field_issuer_url_utf8_failure,
        )?,
        jwks_url: bytes_to_string(
            value.jwks_url.as_slice(),
            counter_field_jwks_url_utf8_failure,
        )?,
        alg: bytes_to_string(value.alg.as_slice(), counter_field_algorithm_utf8_failure)?,
        kid: bytes_to_string(value.kid.as_slice(), counter_field_kid_utf8_failure)?,
        issued_at_unix: value.issued_at_unix,
        compact_jws_token: bytes_to_string(
            value.compact_jws_token.as_slice(),
            counter_field_compact_token_utf8_failure,
        )?,
        key_history_mode: bytes_to_string(
            value.key_history_mode.as_slice(),
            counter_field_key_history_mode_utf8_failure,
        )?,
        jwks_snapshot_sha256: bytes_to_string(
            value.jwks_snapshot_sha256.as_slice(),
            counter_field_snapshot_digest_utf8_failure,
        )?,
        key_history_entry_id: bytes_to_string(
            value.key_history_entry_id.as_slice(),
            counter_field_history_entry_id_utf8_failure,
        )?,
    })
}

fn algorithm_from_str(value: &str) -> Result<Algorithm, IdentityAssertionVerificationError> {
    match value {
        "EdDSA" => Ok(Algorithm::EdDSA),
        "RS256" => Ok(Algorithm::RS256),
        _ => Err(IdentityAssertionVerificationError::CounterAlgorithmUnsupported),
    }
}

fn bytes_to_string(
    bytes: &[u8],
    failure: fn(std::string::FromUtf8Error) -> IdentityAssertionVerificationError,
) -> Result<String, IdentityAssertionVerificationError> {
    String::from_utf8(bytes.to_vec()).map_err(failure)
}

pub fn identity_assertion_sha256_hex(assertion_bytes: &[u8]) -> String {
    sha256_hex(assertion_bytes)
}

pub fn clerk_counter_jwt_key_history_entry_id(
    issuer_url: &str,
    kid: &str,
    jwks_snapshot_bytes: &[u8],
) -> String {
    let snapshot_digest = clerk_jwks_snapshot_sha256_hex(jwks_snapshot_bytes);
    let issuer_digest = clerk_jwks_issuer_sha256_hex(issuer_url);
    let kid_fragment = kid
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    format!(
        "clerk-counterjwt-{}-{}-{}",
        kid_fragment,
        &issuer_digest[..12],
        &snapshot_digest[..16]
    )
}

pub fn clerk_counter_jwt_claims_from_compact_token(
    compact_jws_token: &str,
) -> Result<ClerkCounterJwtClaims, IdentityAssertionVerificationError> {
    compact_jws_claims(
        compact_jws_token,
        &IdentityAssertionVerificationError::COMPACT_CLAIMS_FAILURES,
    )
}

pub fn clerk_counter_jwt_issuer_url_from_compact_token(
    compact_jws_token: &str,
) -> Result<String, IdentityAssertionVerificationError> {
    compact_jws_registered_claims(compact_jws_token)?
        .iss
        .as_deref()
        .map(str::trim)
        .filter(|issuer| issuer.starts_with("https://") || issuer.starts_with("http://"))
        .map(|issuer| issuer.trim_end_matches('/').to_string())
        .ok_or(IdentityAssertionVerificationError::CounterIssuerInvalid)
}

pub fn clerk_counter_jwt_field_from_compact_token(
    compact_jws_token: &str,
    jwks_snapshot_bytes: &[u8],
) -> Result<ClerkCounterJwtField, IdentityAssertionVerificationError> {
    let header = decode_header(compact_jws_token).map_err(|error| {
        IdentityAssertionVerificationError::COUNTER_FIELD_HEADER_FAILURES.failure(&error)
    })?;
    let kid = header
        .kid
        .as_deref()
        .map(str::trim)
        .filter(|kid| !kid.is_empty())
        .ok_or(IdentityAssertionVerificationError::CounterFieldKidMissing)?
        .to_string();
    let alg = match header.alg {
        Algorithm::RS256 => "RS256".to_string(),
        Algorithm::EdDSA => "EdDSA".to_string(),
        _ => return Err(IdentityAssertionVerificationError::CounterFieldAlgorithmUnsupported),
    };
    let issuer_url = clerk_counter_jwt_issuer_url_from_compact_token(compact_jws_token)?;
    let claims = compact_jws_registered_claims(compact_jws_token)?;
    let issued_at_unix = claims
        .iat
        .filter(|issued_at| *issued_at > 0)
        .ok_or(IdentityAssertionVerificationError::CounterFieldIssuedAtInvalid)?;
    Ok(ClerkCounterJwtField {
        format_tag: FACETS_CLERK_COUNTER_JWT_FORMAT_TAG.to_string(),
        jwks_url: format!("{issuer_url}/.well-known/jwks.json"),
        key_history_entry_id: clerk_counter_jwt_key_history_entry_id(
            &issuer_url,
            &kid,
            jwks_snapshot_bytes,
        ),
        jwks_snapshot_sha256: clerk_jwks_snapshot_sha256_hex(jwks_snapshot_bytes),
        key_history_mode: "archived-jwks".to_string(),
        issuer_url,
        alg,
        kid,
        issued_at_unix,
        compact_jws_token: compact_jws_token.to_string(),
    })
}

#[derive(Deserialize)]
struct ClerkCounterJwtRegisteredClaims {
    iss: Option<String>,
    iat: Option<u64>,
}

fn compact_jws_registered_claims(
    compact_jws_token: &str,
) -> Result<ClerkCounterJwtRegisteredClaims, IdentityAssertionVerificationError> {
    compact_jws_claims(
        compact_jws_token,
        &IdentityAssertionVerificationError::REGISTERED_CLAIMS_FAILURES,
    )
}

fn compact_jws_claims<Claims: serde::de::DeserializeOwned>(
    compact_jws_token: &str,
    failures: &CompactClaimsFailures,
) -> Result<Claims, IdentityAssertionVerificationError> {
    let mut segments = compact_jws_token.split('.');
    let (Some(_), Some(payload), Some(_), None) = (
        segments.next(),
        segments.next(),
        segments.next(),
        segments.next(),
    ) else {
        return Err(failures.segments_invalid);
    };
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|error| failures.base64.failure(&error))?;
    serde_json::from_slice(&payload_bytes).map_err(|error| failures.json.failure(&error))
}

pub fn clerk_jwks_snapshot_sha256_hex(jwks_snapshot_bytes: &[u8]) -> String {
    sha256_hex(jwks_snapshot_bytes)
}

pub fn clerk_jwks_issuer_sha256_hex(issuer_url: &str) -> String {
    sha256_hex(issuer_url.as_bytes())
}

#[cfg(feature = "test-support")]
mod test_support;
#[cfg(feature = "test-support")]
pub use test_support::{
    test_clerk_counter_signing_key,
    verify_countersigned_identity_assertion_with_fixture_authorized_party,
    FixtureAuthorizedPartyExactly, LinkCountersignatureClaimsFixture, TestClerkCounterSigningKey,
    FIXTURE_COUNTER_JWT_AUTHORIZED_PARTY,
};

pub fn identity_assertion_account_binding_public_key_sha256_base64url(public_key: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(sha256(public_key))
}

pub fn identity_assertion_invite_inbox_public_key_sha256_base64url(public_key: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(sha256(public_key))
}

#[cfg(test)]
mod tests;
