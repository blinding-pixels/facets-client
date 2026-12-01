use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::vault::LocalRootDerivation;
use crate::LocalRootSecret;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBindingStatementPayload {
    pub binding_version: u64,
    pub facets_account_id: String,
    pub vault_lineage_id: String,
    pub device_id: String,
    pub created_at_unix_ms: u64,
    pub lineage_state: String,
    pub platform_unlock_key_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedAccountBindingStatement {
    pub public_key_base64: String,
    pub payload_base64: String,
    pub signature_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySuccessionProofPayload {
    pub proof_version: u64,
    pub facets_account_id: String,
    pub previous_lineage_id: String,
    pub successor_lineage_id: String,
    pub verified_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRecoverySuccessionProof {
    pub proof_version: u64,
    pub payload_base64: String,
    pub signature_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLinkChallengeResponsePayload {
    pub response_version: u64,
    pub link_challenge_id: String,
    pub backend_acknowledgement: String,
    pub signed_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSessionRefreshProofPayload {
    pub payload_type: String,
    pub proof_version: u64,
    pub facets_account_id: String,
    pub device_id: String,
    pub account_public_key_commitment: String,
    pub device_public_key_commitment: String,
    pub request_nonce: String,
    pub signed_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedSyncLinkChallengeResponse {
    pub response_version: u64,
    pub payload_base64: String,
    pub signature_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedCloudSessionRefreshProof {
    pub proof_version: u64,
    pub payload_base64: String,
    pub signature_base64: String,
}

#[derive(Debug)]
pub enum CloudSessionRefreshProofSigningError {
    PayloadTypeInvalid,
    ProofVersionInvalid,
    Serialize(serde_json::Error),
}

impl From<serde_json::Error> for CloudSessionRefreshProofSigningError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialize(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryProofArtifactVerificationError {
    InvalidEncoding,
    InvalidSignature,
    PublicKeyLengthInvalid,
    PublicKeyPointInvalid,
    SignatureLengthInvalid,
    SignatureVerificationFailed,
}

impl RecoveryProofArtifactVerificationError {
    pub fn public_error(self) -> Self {
        match self {
            Self::InvalidEncoding
            | Self::PublicKeyLengthInvalid
            | Self::PublicKeyPointInvalid
            | Self::SignatureLengthInvalid => Self::InvalidEncoding,
            Self::InvalidSignature | Self::SignatureVerificationFailed => Self::InvalidSignature,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountBindingStatementVerificationError {
    UnsupportedVersion,
    PublicKeyBase64InvalidByte,
    PublicKeyBase64InvalidLength,
    PublicKeyBase64InvalidLastSymbol,
    PublicKeyBase64InvalidPadding,
    PayloadBase64InvalidByte,
    PayloadBase64InvalidLength,
    PayloadBase64InvalidLastSymbol,
    PayloadBase64InvalidPadding,
    SignatureBase64InvalidByte,
    SignatureBase64InvalidLength,
    SignatureBase64InvalidLastSymbol,
    SignatureBase64InvalidPadding,
    PublicKeyLengthInvalid,
    PublicKeyPointInvalid,
    SignatureLengthInvalid,
    SignatureVerificationFailed,
    PayloadJsonIo,
    PayloadJsonSyntax,
    PayloadJsonData,
    PayloadJsonEof,
}

impl AccountBindingStatementVerificationError {
    fn public_key_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::PublicKeyBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::PublicKeyBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::PublicKeyBase64InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::PublicKeyBase64InvalidPadding,
        }
    }
    fn payload_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::PayloadBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::PayloadBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::PayloadBase64InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::PayloadBase64InvalidPadding,
        }
    }
    fn signature_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::SignatureBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::SignatureBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::SignatureBase64InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::SignatureBase64InvalidPadding,
        }
    }
    fn payload_json(error: serde_json::Error) -> Self {
        match error.classify() {
            serde_json::error::Category::Io => Self::PayloadJsonIo,
            serde_json::error::Category::Syntax => Self::PayloadJsonSyntax,
            serde_json::error::Category::Data => Self::PayloadJsonData,
            serde_json::error::Category::Eof => Self::PayloadJsonEof,
        }
    }
}

pub const ACCOUNT_BINDING_STATEMENT_VERSION: u64 = 1;
pub const CLOUD_SESSION_REFRESH_PROOF_PAYLOAD_TYPE: &str = "facets.cloudSession.refresh.v1";
pub const CLOUD_SESSION_REFRESH_PROOF_VERSION: u64 = 1;
pub const SYNC_LINK_CHALLENGE_RESPONSE_VERSION: u64 = 1;

pub fn sign_account_binding_statement(
    local_root: &LocalRootSecret,
    payload: &AccountBindingStatementPayload,
) -> Result<SignedAccountBindingStatement, serde_json::Error> {
    let signing_key = binding_signing_key(local_root);
    let payload_json = serde_json::to_vec(payload)?;
    let signature = signing_key.sign(&payload_json);
    Ok(SignedAccountBindingStatement {
        public_key_base64: STANDARD.encode(signing_key.verifying_key().to_bytes()),
        payload_base64: STANDARD.encode(payload_json),
        signature_base64: STANDARD.encode(signature.to_bytes()),
    })
}

pub fn verify_account_binding_statement(
    signed: &SignedAccountBindingStatement,
) -> Result<AccountBindingStatementPayload, AccountBindingStatementVerificationError> {
    let public_key_bytes = STANDARD
        .decode(&signed.public_key_base64)
        .map_err(AccountBindingStatementVerificationError::public_key_base64)?;
    let public_key_bytes: [u8; 32] = public_key_bytes.as_slice().try_into().map_err(
        |std::array::TryFromSliceError { .. }| {
            AccountBindingStatementVerificationError::PublicKeyLengthInvalid
        },
    )?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes).map_err(
        |ed25519_dalek::SignatureError { .. }| {
            AccountBindingStatementVerificationError::PublicKeyPointInvalid
        },
    )?;
    let payload_bytes = STANDARD
        .decode(&signed.payload_base64)
        .map_err(AccountBindingStatementVerificationError::payload_base64)?;
    let signature_bytes = STANDARD
        .decode(&signed.signature_base64)
        .map_err(AccountBindingStatementVerificationError::signature_base64)?;
    let signature = Signature::from_slice(&signature_bytes).map_err(
        |ed25519_dalek::SignatureError { .. }| {
            AccountBindingStatementVerificationError::SignatureLengthInvalid
        },
    )?;
    verifying_key.verify(&payload_bytes, &signature).map_err(
        |ed25519_dalek::SignatureError { .. }| {
            AccountBindingStatementVerificationError::SignatureVerificationFailed
        },
    )?;
    let payload: AccountBindingStatementPayload = serde_json::from_slice(&payload_bytes)
        .map_err(AccountBindingStatementVerificationError::payload_json)?;
    if payload.binding_version != ACCOUNT_BINDING_STATEMENT_VERSION {
        return Err(AccountBindingStatementVerificationError::UnsupportedVersion);
    }
    Ok(payload)
}

pub fn sign_recovery_succession_proof(
    local_root: &LocalRootSecret,
    payload: &RecoverySuccessionProofPayload,
) -> Result<SignedRecoverySuccessionProof, serde_json::Error> {
    let signing_key = binding_signing_key(local_root);
    let payload_json = serde_json::to_vec(payload)?;
    let signature = signing_key.sign(&payload_json);
    Ok(SignedRecoverySuccessionProof {
        proof_version: payload.proof_version,
        payload_base64: STANDARD.encode(payload_json),
        signature_base64: STANDARD.encode(signature.to_bytes()),
    })
}

pub fn sign_sync_link_challenge_response(
    local_root: &LocalRootSecret,
    payload: &SyncLinkChallengeResponsePayload,
) -> Result<SignedSyncLinkChallengeResponse, serde_json::Error> {
    let signing_key = binding_signing_key(local_root);
    let payload_json = serde_json::to_vec(payload)?;
    let signature = signing_key.sign(&payload_json);
    Ok(SignedSyncLinkChallengeResponse {
        response_version: payload.response_version,
        payload_base64: STANDARD.encode(payload_json),
        signature_base64: STANDARD.encode(signature.to_bytes()),
    })
}

pub fn sign_cloud_session_refresh_proof(
    local_root: &LocalRootSecret,
    payload: &CloudSessionRefreshProofPayload,
) -> Result<SignedCloudSessionRefreshProof, CloudSessionRefreshProofSigningError> {
    if payload.payload_type != CLOUD_SESSION_REFRESH_PROOF_PAYLOAD_TYPE {
        return Err(CloudSessionRefreshProofSigningError::PayloadTypeInvalid);
    }
    if payload.proof_version != CLOUD_SESSION_REFRESH_PROOF_VERSION {
        return Err(CloudSessionRefreshProofSigningError::ProofVersionInvalid);
    }
    let signing_key = binding_signing_key(local_root);
    let payload_json = serde_json::to_vec(payload)?;
    let signature = signing_key.sign(&payload_json);
    Ok(SignedCloudSessionRefreshProof {
        proof_version: payload.proof_version,
        payload_base64: STANDARD.encode(payload_json),
        signature_base64: STANDARD.encode(signature.to_bytes()),
    })
}

pub fn account_binding_public_key_bytes(local_root: &LocalRootSecret) -> Vec<u8> {
    binding_signing_key(local_root)
        .verifying_key()
        .to_bytes()
        .to_vec()
}

pub(crate) fn sign_account_binding_payload_bytes(
    local_root: &LocalRootSecret,
    payload_bytes: &[u8],
) -> Vec<u8> {
    binding_signing_key(local_root)
        .sign(payload_bytes)
        .to_bytes()
        .to_vec()
}

pub(crate) fn verify_account_binding_payload_signature(
    public_key: &[u8],
    payload_bytes: &[u8],
    signature_bytes: &[u8],
) -> Result<(), RecoveryProofArtifactVerificationError> {
    let verifying_key = VerifyingKey::from_bytes(public_key.try_into().map_err(
        |std::array::TryFromSliceError { .. }| {
            RecoveryProofArtifactVerificationError::PublicKeyLengthInvalid
        },
    )?)
    .map_err(|ed25519_dalek::SignatureError { .. }| {
        RecoveryProofArtifactVerificationError::PublicKeyPointInvalid
    })?;
    verify_signed_payload(&verifying_key, payload_bytes, signature_bytes)
}

fn binding_signing_key(local_root: &LocalRootSecret) -> SigningKey {
    let seed = local_root.derive(LocalRootDerivation::AccountBindingSigningKey);
    SigningKey::from_bytes(&seed)
}

fn verify_signed_payload(
    verifying_key: &VerifyingKey,
    payload_bytes: &[u8],
    signature_bytes: &[u8],
) -> Result<(), RecoveryProofArtifactVerificationError> {
    let signature = Signature::from_bytes(signature_bytes.try_into().map_err(
        |std::array::TryFromSliceError { .. }| {
            RecoveryProofArtifactVerificationError::SignatureLengthInvalid
        },
    )?);
    verifying_key.verify(payload_bytes, &signature).map_err(
        |ed25519_dalek::SignatureError { .. }| {
            RecoveryProofArtifactVerificationError::SignatureVerificationFailed
        },
    )
}

pub(super) fn domain_json_payload<T: serde::Serialize>(
    domain: &[u8],
    payload: &T,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = domain.to_vec();
    bytes.extend(serde_json::to_vec(payload)?);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_binding_key_stays_bound_to_the_device_independent_vault_root_derivation() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let same_root_on_another_device =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let different_root =
            LocalRootSecret::from_bytes(vec![8_u8; 32]).expect("test local root should build");
        let derived_seed = local_root.derive(LocalRootDerivation::AccountBindingSigningKey);
        let derived_seed_hex: String = derived_seed
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            derived_seed_hex,
            "ec72c3ccf5bb48b5dfbbcaa6c6f66d3d066ca63ebef2dfae843bb4bc583418a1"
        );
        let independently_derived_signing_key = SigningKey::from_bytes(&derived_seed);
        let public_key: String = account_binding_public_key_bytes(&local_root)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            public_key,
            "6e6f1aff4c9b6645fb2cb7cdded3f16ed98e3f84082c0639a7e649baee23fc3b"
        );
        assert_eq!(
            account_binding_public_key_bytes(&local_root),
            independently_derived_signing_key
                .verifying_key()
                .to_bytes()
                .to_vec()
        );
        assert_eq!(
            account_binding_public_key_bytes(&local_root),
            account_binding_public_key_bytes(&same_root_on_another_device)
        );
        assert_ne!(
            account_binding_public_key_bytes(&local_root),
            account_binding_public_key_bytes(&different_root)
        );
        let payload = b"account-key-vault-root-derivation-proof";
        assert_eq!(
            sign_account_binding_payload_bytes(&local_root, payload),
            independently_derived_signing_key
                .sign(payload)
                .to_bytes()
                .to_vec()
        );
    }

    #[test]
    fn account_binding_statement_verification_rejects_every_authority_substitution() {
        let root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let other_root =
            LocalRootSecret::from_bytes(vec![8_u8; 32]).expect("test local root should build");
        let payload = AccountBindingStatementPayload {
            binding_version: ACCOUNT_BINDING_STATEMENT_VERSION,
            facets_account_id: "account-a".to_string(),
            vault_lineage_id: "lineage-a".to_string(),
            device_id: "device-a".to_string(),
            created_at_unix_ms: 42,
            lineage_state: "active".to_string(),
            platform_unlock_key_fingerprint: "p256-sha256:test".to_string(),
        };
        let signed = sign_account_binding_statement(&root, &payload)
            .expect("account binding statement should sign");
        assert_eq!(
            verify_account_binding_statement(&signed),
            Ok(payload.clone())
        );

        let mut wrong_key = signed.clone();
        wrong_key.public_key_base64 =
            STANDARD.encode(account_binding_public_key_bytes(&other_root));
        let mut wrong_payload = signed.clone();
        wrong_payload.payload_base64 = STANDARD.encode(b"{}");
        let mut wrong_signature = signed.clone();
        let mut signature = STANDARD
            .decode(&wrong_signature.signature_base64)
            .expect("signature should decode");
        *signature
            .first_mut()
            .expect("signature should contain at least one byte") ^= 1;
        wrong_signature.signature_base64 = STANDARD.encode(signature);
        for (case, candidate) in [
            ("public-key", wrong_key),
            ("payload", wrong_payload),
            ("signature", wrong_signature),
        ] {
            assert_eq!(
                verify_account_binding_statement(&candidate),
                Err(AccountBindingStatementVerificationError::SignatureVerificationFailed),
                "{case} substitution must fail"
            );
        }

        let mut unsupported = payload;
        unsupported.binding_version += 1;
        let unsupported = sign_account_binding_statement(&root, &unsupported)
            .expect("unsupported statement should still serialize");
        assert_eq!(
            verify_account_binding_statement(&unsupported),
            Err(AccountBindingStatementVerificationError::UnsupportedVersion)
        );
    }
}
