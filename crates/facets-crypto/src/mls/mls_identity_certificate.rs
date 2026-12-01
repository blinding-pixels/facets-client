use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

use crate::{
    identity::account_binding::{
        account_binding_public_key_bytes, sign_account_binding_payload_bytes,
        verify_account_binding_payload_signature,
    },
    sign_openmls_device_authority, verify_openmls_device_authority, LocalRootSecret,
    OpenMlsDeviceSigningKeyPair, TlsCodecFailure, TlsCodecFailureSite,
};

pub const FACETS_MLS_CREDENTIAL_TYPE_ID: u16 = 0xFACC;
pub const FACETS_MLS_CERTIFICATE_SCHEMA_VERSION: u16 = 1;
pub const FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FacetsMlsCertificateError {
    MalformedEncoding,
    UnsupportedVersion,
    VersionMismatch,
    UnsupportedAlgorithmSuite,
    AuthorityGenerationRejected,
    FieldInconsistency,
    EmptyField,
    TlsCodec(TlsCodecFailureSite, TlsCodecFailure),
    LeafSigning(crate::EnvelopeCryptoError),
    DeviceSignatureVerification(crate::RecoveryProofArtifactVerificationError),
    LeafVerification(crate::EnvelopeCryptoError),
    Utf8Incomplete,
    Utf8Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceIdentityCertificateIssueRequest {
    pub account_id: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub device_identity_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub algorithm_suite: u16,
    pub reserved_attestation: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlsLeafCertificateIssueRequest {
    pub device_identity_public_key: Vec<u8>,
    pub mls_leaf_signing_public_key: Vec<u8>,
    pub participant_id: String,
    pub authority_generation: u64,
    pub algorithm_suite: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDeviceIdentityCertificate {
    pub account_id: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub device_identity_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub algorithm_suite: u16,
    pub reserved_attestation: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedMlsLeafCertificate {
    pub device_identity_public_key: Vec<u8>,
    pub mls_leaf_signing_public_key: Vec<u8>,
    pub participant_id: String,
    pub authority_generation: u64,
    pub algorithm_suite: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetsMlsCredentialChain {
    pub device_identity_certificate_bytes: Vec<u8>,
    pub mls_leaf_certificate_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetsMlsCredentialChainValidationContext {
    pub expected_account_binding_public_key: Vec<u8>,
    pub expected_account_id: String,
    pub expected_device_id: Option<String>,
    pub expected_device_binding_id: String,
    pub expected_participant_id: Option<String>,
    pub expected_mls_leaf_signing_public_key: Vec<u8>,
    pub current_authority_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedFacetsMlsCredentialChain {
    pub device_identity: VerifiedDeviceIdentityCertificate,
    pub mls_leaf: VerifiedMlsLeafCertificate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedFacetsMlsCredentialIdentity {
    pub account_id: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub participant_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub device_identity_public_key: Vec<u8>,
    pub mls_leaf_signing_public_key: Vec<u8>,
    pub authority_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct DeviceIdentityCertificatePayloadV1 {
    version: u16,
    algorithm_suite: u16,
    authority_generation: u64,
    account_id: VLBytes,
    device_id: VLBytes,
    device_binding_id: VLBytes,
    account_binding_public_key: VLBytes,
    device_identity_public_key: VLBytes,
    reserved_attestation: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct DeviceIdentityCertificateV1 {
    payload: DeviceIdentityCertificatePayloadV1,
    signature: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct MlsLeafCertificatePayloadV1 {
    version: u16,
    algorithm_suite: u16,
    authority_generation: u64,
    device_identity_public_key: VLBytes,
    mls_leaf_signing_public_key: VLBytes,
    participant_id: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct MlsLeafCertificateV1 {
    payload: MlsLeafCertificatePayloadV1,
    signature: VLBytes,
}

#[derive(Debug, Clone, PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct FacetsMlsCredentialChainV1 {
    version: u16,
    device_identity_certificate: VLBytes,
    mls_leaf_certificate: VLBytes,
}

pub fn issue_device_identity_certificate(
    local_root: &LocalRootSecret,
    request: DeviceIdentityCertificateIssueRequest,
) -> Result<Vec<u8>, FacetsMlsCertificateError> {
    validate_issue_common(
        request.authority_generation,
        request.algorithm_suite,
        [
            request.account_id.as_bytes(),
            request.device_id.as_bytes(),
            request.device_binding_id.as_bytes(),
            request.device_identity_public_key.as_slice(),
        ],
    )?;
    let account_binding_public_key = account_binding_public_key_bytes(local_root);
    let payload = DeviceIdentityCertificatePayloadV1 {
        version: FACETS_MLS_CERTIFICATE_SCHEMA_VERSION,
        algorithm_suite: request.algorithm_suite,
        authority_generation: request.authority_generation,
        account_id: request.account_id.into_bytes().into(),
        device_id: request.device_id.into_bytes().into(),
        device_binding_id: request.device_binding_id.into_bytes().into(),
        account_binding_public_key: account_binding_public_key.into(),
        device_identity_public_key: request.device_identity_public_key.into(),
        reserved_attestation: request.reserved_attestation.into(),
    };
    let payload_bytes = payload.tls_serialize_detached().map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateDevicePayloadEncoding,
            error.into(),
        )
    })?;
    let signature = sign_account_binding_payload_bytes(local_root, &payload_bytes);
    DeviceIdentityCertificateV1 {
        payload,
        signature: signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateDeviceCertificateEncoding,
            error.into(),
        )
    })
}

pub fn issue_mls_leaf_certificate(
    device_identity_signer: &OpenMlsDeviceSigningKeyPair,
    request: MlsLeafCertificateIssueRequest,
) -> Result<Vec<u8>, FacetsMlsCertificateError> {
    validate_issue_common(
        request.authority_generation,
        request.algorithm_suite,
        [
            request.device_identity_public_key.as_slice(),
            request.mls_leaf_signing_public_key.as_slice(),
            request.participant_id.as_bytes(),
            device_identity_signer.public_key(),
        ],
    )?;
    if device_identity_signer.public_key() != request.device_identity_public_key.as_slice() {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    let payload = MlsLeafCertificatePayloadV1 {
        version: FACETS_MLS_CERTIFICATE_SCHEMA_VERSION,
        algorithm_suite: request.algorithm_suite,
        authority_generation: request.authority_generation,
        device_identity_public_key: request.device_identity_public_key.into(),
        mls_leaf_signing_public_key: request.mls_leaf_signing_public_key.into(),
        participant_id: request.participant_id.into_bytes().into(),
    };
    let payload_bytes = payload.tls_serialize_detached().map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateLeafPayloadEncoding,
            error.into(),
        )
    })?;
    let signature = sign_openmls_device_authority(device_identity_signer, &payload_bytes)
        .map_err(FacetsMlsCertificateError::LeafSigning)?;
    MlsLeafCertificateV1 {
        payload,
        signature: signature.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateLeafCertificateEncoding,
            error.into(),
        )
    })
}

pub fn encode_facets_mls_credential_chain(
    chain: FacetsMlsCredentialChain,
) -> Result<Vec<u8>, FacetsMlsCertificateError> {
    if chain.device_identity_certificate_bytes.is_empty()
        || chain.mls_leaf_certificate_bytes.is_empty()
    {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    FacetsMlsCredentialChainV1 {
        version: FACETS_MLS_CERTIFICATE_SCHEMA_VERSION,
        device_identity_certificate: chain.device_identity_certificate_bytes.into(),
        mls_leaf_certificate: chain.mls_leaf_certificate_bytes.into(),
    }
    .tls_serialize_detached()
    .map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateCredentialChainEncoding,
            error.into(),
        )
    })
}

pub fn decode_facets_mls_credential_chain(
    credential_bytes: &[u8],
) -> Result<FacetsMlsCredentialChain, FacetsMlsCertificateError> {
    ensure_supported_version_prefix(credential_bytes)?;
    let chain = decode_tls_exact_bytes::<FacetsMlsCredentialChainV1>(credential_bytes).map_err(
        |error| {
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateCredentialChainDecoding,
                error.into(),
            )
        },
    )?;
    if chain.version != FACETS_MLS_CERTIFICATE_SCHEMA_VERSION {
        return Err(FacetsMlsCertificateError::UnsupportedVersion);
    }
    if chain.device_identity_certificate.as_slice().is_empty()
        || chain.mls_leaf_certificate.as_slice().is_empty()
    {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    Ok(FacetsMlsCredentialChain {
        device_identity_certificate_bytes: chain.device_identity_certificate.as_slice().to_vec(),
        mls_leaf_certificate_bytes: chain.mls_leaf_certificate.as_slice().to_vec(),
    })
}

pub fn unverified_identity_from_facets_mls_credential_chain(
    credential_bytes: &[u8],
) -> Result<UnverifiedFacetsMlsCredentialIdentity, FacetsMlsCertificateError> {
    let chain = decode_facets_mls_credential_chain(credential_bytes)?;
    ensure_supported_version_prefix(&chain.device_identity_certificate_bytes)?;
    ensure_supported_version_prefix(&chain.mls_leaf_certificate_bytes)?;
    let device_certificate = decode_tls_exact_bytes::<DeviceIdentityCertificateV1>(
        &chain.device_identity_certificate_bytes,
    )
    .map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateUnverifiedDeviceCertificateDecoding,
            error.into(),
        )
    })?;
    let mls_leaf_certificate = decode_tls_exact_bytes::<MlsLeafCertificateV1>(
        &chain.mls_leaf_certificate_bytes,
    )
    .map_err(|error| {
        FacetsMlsCertificateError::TlsCodec(
            TlsCodecFailureSite::CredentialCertificateUnverifiedLeafCertificateDecoding,
            error.into(),
        )
    })?;
    validate_payload_header(
        device_certificate.payload.version,
        device_certificate.payload.algorithm_suite,
        device_certificate.payload.authority_generation,
        device_certificate.payload.authority_generation,
    )?;
    validate_payload_header(
        mls_leaf_certificate.payload.version,
        mls_leaf_certificate.payload.algorithm_suite,
        mls_leaf_certificate.payload.authority_generation,
        mls_leaf_certificate.payload.authority_generation,
    )?;
    let device_identity = device_payload_to_verified(device_certificate.payload)?;
    let mls_leaf = leaf_payload_to_verified(mls_leaf_certificate.payload)?;
    if device_identity.device_identity_public_key != mls_leaf.device_identity_public_key
        || device_identity.authority_generation != mls_leaf.authority_generation
        || device_identity.algorithm_suite != mls_leaf.algorithm_suite
    {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    Ok(UnverifiedFacetsMlsCredentialIdentity {
        account_id: device_identity.account_id,
        device_id: device_identity.device_id,
        device_binding_id: device_identity.device_binding_id,
        participant_id: mls_leaf.participant_id,
        account_binding_public_key: device_identity.account_binding_public_key,
        device_identity_public_key: device_identity.device_identity_public_key,
        mls_leaf_signing_public_key: mls_leaf.mls_leaf_signing_public_key,
        authority_generation: device_identity.authority_generation,
    })
}

pub fn verify_device_identity_certificate(
    certificate_bytes: &[u8],
    expected_account_binding_public_key: &[u8],
    current_authority_generation: u64,
) -> Result<VerifiedDeviceIdentityCertificate, FacetsMlsCertificateError> {
    if expected_account_binding_public_key.is_empty() || current_authority_generation == 0 {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    ensure_supported_version_prefix(certificate_bytes)?;
    let certificate = decode_tls_exact_bytes::<DeviceIdentityCertificateV1>(certificate_bytes)
        .map_err(|error| {
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateDeviceCertificateDecoding,
                error.into(),
            )
        })?;
    validate_payload_header(
        certificate.payload.version,
        certificate.payload.algorithm_suite,
        certificate.payload.authority_generation,
        current_authority_generation,
    )?;
    let payload_bytes = certificate
        .payload
        .tls_serialize_detached()
        .map_err(|error| {
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateDeviceVerifiedPayloadEncoding,
                error.into(),
            )
        })?;
    verify_account_binding_payload_signature(
        expected_account_binding_public_key,
        &payload_bytes,
        certificate.signature.as_slice(),
    )
    .map_err(FacetsMlsCertificateError::DeviceSignatureVerification)?;
    device_payload_to_verified(certificate.payload)
}

pub fn verify_mls_leaf_certificate(
    certificate_bytes: &[u8],
    expected_device_identity_public_key: &[u8],
    current_authority_generation: u64,
) -> Result<VerifiedMlsLeafCertificate, FacetsMlsCertificateError> {
    if expected_device_identity_public_key.is_empty() || current_authority_generation == 0 {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    ensure_supported_version_prefix(certificate_bytes)?;
    let certificate =
        decode_tls_exact_bytes::<MlsLeafCertificateV1>(certificate_bytes).map_err(|error| {
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateLeafCertificateDecoding,
                error.into(),
            )
        })?;
    validate_payload_header(
        certificate.payload.version,
        certificate.payload.algorithm_suite,
        certificate.payload.authority_generation,
        current_authority_generation,
    )?;
    if certificate.payload.device_identity_public_key.as_slice()
        != expected_device_identity_public_key
    {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    let payload_bytes = certificate
        .payload
        .tls_serialize_detached()
        .map_err(|error| {
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateLeafVerifiedPayloadEncoding,
                error.into(),
            )
        })?;
    verify_openmls_device_authority(
        expected_device_identity_public_key,
        &payload_bytes,
        certificate.signature.as_slice(),
    )
    .map_err(FacetsMlsCertificateError::LeafVerification)?;
    leaf_payload_to_verified(certificate.payload)
}

pub fn verify_facets_mls_credential_chain(
    credential_bytes: &[u8],
    context: &FacetsMlsCredentialChainValidationContext,
) -> Result<VerifiedFacetsMlsCredentialChain, FacetsMlsCertificateError> {
    validate_context(context)?;
    let chain = decode_facets_mls_credential_chain(credential_bytes)?;
    let device_identity = verify_device_identity_certificate(
        &chain.device_identity_certificate_bytes,
        &context.expected_account_binding_public_key,
        context.current_authority_generation,
    )?;
    let mls_leaf = verify_mls_leaf_certificate(
        &chain.mls_leaf_certificate_bytes,
        &device_identity.device_identity_public_key,
        context.current_authority_generation,
    )?;
    if device_identity.account_id != context.expected_account_id
        || context
            .expected_device_id
            .as_ref()
            .is_some_and(|expected| *expected != device_identity.device_id)
        || device_identity.device_binding_id != context.expected_device_binding_id
        || device_identity.account_binding_public_key != context.expected_account_binding_public_key
        || context
            .expected_participant_id
            .as_ref()
            .is_some_and(|expected| *expected != mls_leaf.participant_id)
        || mls_leaf.mls_leaf_signing_public_key != context.expected_mls_leaf_signing_public_key
        || mls_leaf.device_identity_public_key != device_identity.device_identity_public_key
    {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    if device_identity.authority_generation != mls_leaf.authority_generation {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    if device_identity.algorithm_suite != mls_leaf.algorithm_suite {
        return Err(FacetsMlsCertificateError::FieldInconsistency);
    }
    Ok(VerifiedFacetsMlsCredentialChain {
        device_identity,
        mls_leaf,
    })
}

fn validate_issue_common<'a>(
    authority_generation: u64,
    algorithm_suite: u16,
    required_fields: impl IntoIterator<Item = &'a [u8]>,
) -> Result<(), FacetsMlsCertificateError> {
    if authority_generation == 0 || required_fields.into_iter().any(|field| field.is_empty()) {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    if algorithm_suite != FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1 {
        return Err(FacetsMlsCertificateError::UnsupportedAlgorithmSuite);
    }
    Ok(())
}

fn validate_context(
    context: &FacetsMlsCredentialChainValidationContext,
) -> Result<(), FacetsMlsCertificateError> {
    validate_issue_common(
        context.current_authority_generation,
        FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
        [
            context.expected_account_binding_public_key.as_slice(),
            context.expected_account_id.as_bytes(),
            context
                .expected_device_id
                .as_deref()
                .unwrap_or("unbound")
                .as_bytes(),
            context.expected_device_binding_id.as_bytes(),
            context
                .expected_participant_id
                .as_deref()
                .unwrap_or("unbound")
                .as_bytes(),
            context.expected_mls_leaf_signing_public_key.as_slice(),
        ],
    )
}

fn validate_payload_header(
    version: u16,
    algorithm_suite: u16,
    authority_generation: u64,
    current_authority_generation: u64,
) -> Result<(), FacetsMlsCertificateError> {
    if version != FACETS_MLS_CERTIFICATE_SCHEMA_VERSION {
        return Err(FacetsMlsCertificateError::UnsupportedVersion);
    }
    if algorithm_suite != FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1 {
        return Err(FacetsMlsCertificateError::UnsupportedAlgorithmSuite);
    }
    if authority_generation == 0 || current_authority_generation == 0 {
        return Err(FacetsMlsCertificateError::AuthorityGenerationRejected);
    }
    if authority_generation < current_authority_generation {
        return Err(FacetsMlsCertificateError::AuthorityGenerationRejected);
    }
    if authority_generation != current_authority_generation {
        return Err(FacetsMlsCertificateError::AuthorityGenerationRejected);
    }
    Ok(())
}

fn ensure_supported_version_prefix(bytes: &[u8]) -> Result<(), FacetsMlsCertificateError> {
    if bytes.len() < 2 {
        return Err(FacetsMlsCertificateError::MalformedEncoding);
    }
    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    if version != FACETS_MLS_CERTIFICATE_SCHEMA_VERSION {
        return Err(FacetsMlsCertificateError::UnsupportedVersion);
    }
    Ok(())
}

fn device_payload_to_verified(
    payload: DeviceIdentityCertificatePayloadV1,
) -> Result<VerifiedDeviceIdentityCertificate, FacetsMlsCertificateError> {
    let account_id = bytes_to_string(payload.account_id.as_slice())?;
    let device_id = bytes_to_string(payload.device_id.as_slice())?;
    let device_binding_id = bytes_to_string(payload.device_binding_id.as_slice())?;
    if account_id.trim().is_empty()
        || device_id.trim().is_empty()
        || device_binding_id.trim().is_empty()
        || payload.account_binding_public_key.as_slice().is_empty()
        || payload.device_identity_public_key.as_slice().is_empty()
    {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    Ok(VerifiedDeviceIdentityCertificate {
        account_id,
        device_id,
        device_binding_id,
        account_binding_public_key: payload.account_binding_public_key.as_slice().to_vec(),
        device_identity_public_key: payload.device_identity_public_key.as_slice().to_vec(),
        authority_generation: payload.authority_generation,
        algorithm_suite: payload.algorithm_suite,
        reserved_attestation: payload.reserved_attestation.as_slice().to_vec(),
    })
}

fn leaf_payload_to_verified(
    payload: MlsLeafCertificatePayloadV1,
) -> Result<VerifiedMlsLeafCertificate, FacetsMlsCertificateError> {
    let participant_id = bytes_to_string(payload.participant_id.as_slice())?;
    if participant_id.trim().is_empty()
        || payload.device_identity_public_key.as_slice().is_empty()
        || payload.mls_leaf_signing_public_key.as_slice().is_empty()
    {
        return Err(FacetsMlsCertificateError::EmptyField);
    }
    Ok(VerifiedMlsLeafCertificate {
        device_identity_public_key: payload.device_identity_public_key.as_slice().to_vec(),
        mls_leaf_signing_public_key: payload.mls_leaf_signing_public_key.as_slice().to_vec(),
        participant_id,
        authority_generation: payload.authority_generation,
        algorithm_suite: payload.algorithm_suite,
    })
}

fn bytes_to_string(bytes: &[u8]) -> Result<String, FacetsMlsCertificateError> {
    String::from_utf8(bytes.to_vec()).map_err(|error| match error.utf8_error().error_len() {
        Some(_) => FacetsMlsCertificateError::Utf8Invalid,
        None => FacetsMlsCertificateError::Utf8Incomplete,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account_binding_public_key_bytes, export_openmls_device_signing_key_pair_bytes,
        generate_openmls_device_signing_key_pair,
    };

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("test root should build")
    }

    fn chain_for_generation(
        generation: u64,
    ) -> (
        Vec<u8>,
        FacetsMlsCredentialChainValidationContext,
        Vec<u8>,
        Vec<u8>,
    ) {
        let local_root = root(7);
        let account_binding_public_key = account_binding_public_key_bytes(&local_root);
        let device_identity = generate_openmls_device_signing_key_pair()
            .expect("device identity key should generate");
        let mls_leaf =
            generate_openmls_device_signing_key_pair().expect("leaf key should generate");
        let (device_identity_public_key, _) =
            export_openmls_device_signing_key_pair_bytes(&device_identity);
        let (mls_leaf_public_key, _) = export_openmls_device_signing_key_pair_bytes(&mls_leaf);
        let device_cert = issue_device_identity_certificate(
            &local_root,
            DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                device_binding_id: "binding-a".to_string(),
                device_identity_public_key: device_identity_public_key.clone(),
                authority_generation: generation,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .expect("device cert should issue");
        let leaf_cert = issue_mls_leaf_certificate(
            &device_identity,
            MlsLeafCertificateIssueRequest {
                device_identity_public_key,
                mls_leaf_signing_public_key: mls_leaf_public_key.clone(),
                participant_id: "participant-a".to_string(),
                authority_generation: generation,
                algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            },
        )
        .expect("leaf cert should issue");
        let credential = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
            device_identity_certificate_bytes: device_cert.clone(),
            mls_leaf_certificate_bytes: leaf_cert.clone(),
        })
        .expect("chain should encode");
        (
            credential,
            FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: account_binding_public_key,
                expected_account_id: "account-a".to_string(),
                expected_device_id: Some("device-a".to_string()),
                expected_device_binding_id: "binding-a".to_string(),
                expected_participant_id: Some("participant-a".to_string()),
                expected_mls_leaf_signing_public_key: mls_leaf_public_key,
                current_authority_generation: generation,
            },
            device_cert,
            leaf_cert,
        )
    }

    #[test]
    fn an_unbound_device_id_still_binds_the_binding_id_account_participant_and_leaf_key() {
        let (credential, mut context, _, _) = chain_for_generation(1);
        context.expected_device_id = None;
        let verified = verify_facets_mls_credential_chain(&credential, &context).expect("verify");
        assert_eq!(verified.device_identity.device_id, "device-a");
        let mut wrong_device = context.clone();
        wrong_device.expected_device_id = Some("device-b".to_string());
        assert_eq!(
            verify_facets_mls_credential_chain(&credential, &wrong_device),
            Err(FacetsMlsCertificateError::FieldInconsistency)
        );
        for mutate in [
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_device_binding_id = "binding-b".to_string()
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_account_id = "account-b".to_string()
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_participant_id = Some("participant-b".to_string())
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_mls_leaf_signing_public_key = vec![9_u8; 32]
            },
        ] {
            let mut refused = context.clone();
            mutate(&mut refused);
            assert_eq!(
                verify_facets_mls_credential_chain(&credential, &refused),
                Err(FacetsMlsCertificateError::FieldInconsistency)
            );
        }
    }

    #[test]
    fn an_unbound_participant_id_still_binds_the_device_account_and_leaf_key() {
        let (credential, mut context, _, _) = chain_for_generation(1);
        context.expected_participant_id = None;
        let verified = verify_facets_mls_credential_chain(&credential, &context).expect("verify");
        assert_eq!(verified.mls_leaf.participant_id, "participant-a");
        for mutate in [
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_participant_id = Some("participant-b".to_string())
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_device_binding_id = "binding-b".to_string()
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_account_id = "account-b".to_string()
            },
            |context: &mut FacetsMlsCredentialChainValidationContext| {
                context.expected_mls_leaf_signing_public_key = vec![9_u8; 32]
            },
        ] {
            let mut refused = context.clone();
            mutate(&mut refused);
            assert_eq!(
                verify_facets_mls_credential_chain(&credential, &refused),
                Err(FacetsMlsCertificateError::FieldInconsistency)
            );
        }
    }

    #[test]
    fn certificate_chain_round_trips_verifies_and_rejects_empty_certificates() {
        let (credential, context, device_cert, leaf_cert) = chain_for_generation(1);
        let decoded = decode_facets_mls_credential_chain(&credential).expect("decode");
        assert_eq!(decoded.device_identity_certificate_bytes, device_cert);
        assert_eq!(decoded.mls_leaf_certificate_bytes, leaf_cert);
        let verified =
            verify_facets_mls_credential_chain(&credential, &context).expect("verify chain");
        assert_eq!(verified.device_identity.account_id, "account-a");
        assert_eq!(verified.mls_leaf.participant_id, "participant-a");

        for (device_identity_certificate, mls_leaf_certificate) in
            [(Vec::new(), leaf_cert), (device_cert, Vec::new())]
        {
            assert_eq!(
                encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
                    device_identity_certificate_bytes: device_identity_certificate.clone(),
                    mls_leaf_certificate_bytes: mls_leaf_certificate.clone(),
                })
                .unwrap_err(),
                FacetsMlsCertificateError::EmptyField
            );
            let wire = FacetsMlsCredentialChainV1 {
                version: FACETS_MLS_CERTIFICATE_SCHEMA_VERSION,
                device_identity_certificate: device_identity_certificate.into(),
                mls_leaf_certificate: mls_leaf_certificate.into(),
            }
            .tls_serialize_detached()
            .expect("wire chain should serialize");
            assert_eq!(
                decode_facets_mls_credential_chain(&wire).unwrap_err(),
                FacetsMlsCertificateError::EmptyField
            );
        }
    }

    #[test]
    fn identical_logical_device_certificate_bytes_are_deterministic() {
        let local_root = root(8);
        let device_identity = generate_openmls_device_signing_key_pair()
            .expect("device identity key should generate");
        let public_key = device_identity.public_key().to_vec();
        let request = DeviceIdentityCertificateIssueRequest {
            account_id: "account-a".to_string(),
            device_id: "device-a".to_string(),
            device_binding_id: "binding-a".to_string(),
            device_identity_public_key: public_key,
            authority_generation: 1,
            algorithm_suite: FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            reserved_attestation: Vec::new(),
        };
        let first = issue_device_identity_certificate(&local_root, request.clone()).unwrap();
        let second = issue_device_identity_certificate(&local_root, request).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn attestation_slot_is_inside_signed_payload() {
        let (credential, context, mut device_cert, _leaf_cert) = chain_for_generation(1);
        assert!(verify_facets_mls_credential_chain(&credential, &context).is_ok());
        let mut decoded = decode_tls_exact_bytes::<DeviceIdentityCertificateV1>(&device_cert)
            .expect("device cert should decode");
        decoded.payload.reserved_attestation = vec![1].into();
        device_cert = decoded
            .tls_serialize_detached()
            .expect("tampered cert should encode");
        let tampered = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
            device_identity_certificate_bytes: device_cert,
            mls_leaf_certificate_bytes: decode_facets_mls_credential_chain(&credential)
                .unwrap()
                .mls_leaf_certificate_bytes,
        })
        .unwrap();
        let error = verify_facets_mls_credential_chain(&tampered, &context).unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::DeviceSignatureVerification(
                crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
            )
        );
    }

    #[test]
    fn pre_recovery_generation_is_rejected() {
        let (credential, mut context, _device_cert, _leaf_cert) = chain_for_generation(1);
        context.current_authority_generation = 2;
        let error = verify_facets_mls_credential_chain(&credential, &context).unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::AuthorityGenerationRejected
        );
    }

    #[test]
    fn future_generation_is_rejected_as_generation_rejection() {
        let (credential, mut context, _device_cert, _leaf_cert) = chain_for_generation(2);
        context.current_authority_generation = 1;
        let error = verify_facets_mls_credential_chain(&credential, &context).unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::AuthorityGenerationRejected
        );
    }

    #[test]
    fn unrooted_account_binding_key_is_rejected() {
        let (credential, mut context, _device_cert, _leaf_cert) = chain_for_generation(1);
        context.expected_account_binding_public_key = account_binding_public_key_bytes(&root(9));
        let error = verify_facets_mls_credential_chain(&credential, &context).unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::DeviceSignatureVerification(
                crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
            )
        );
    }

    #[test]
    fn leaf_public_key_mismatch_is_rejected() {
        let (credential, mut context, _device_cert, _leaf_cert) = chain_for_generation(1);
        context.expected_mls_leaf_signing_public_key = vec![9; 32];
        let error = verify_facets_mls_credential_chain(&credential, &context).unwrap_err();
        assert_eq!(error, FacetsMlsCertificateError::FieldInconsistency);
    }

    #[test]
    fn unverified_identity_rejects_zero_generation_chain() {
        let (_credential, _context, mut device_cert, mut leaf_cert) = chain_for_generation(1);
        let mut decoded_device =
            decode_tls_exact_bytes::<DeviceIdentityCertificateV1>(&device_cert)
                .expect("device cert should decode");
        decoded_device.payload.authority_generation = 0;
        device_cert = decoded_device
            .tls_serialize_detached()
            .expect("zero-generation device cert should encode");
        let mut decoded_leaf = decode_tls_exact_bytes::<MlsLeafCertificateV1>(&leaf_cert)
            .expect("leaf cert should decode");
        decoded_leaf.payload.authority_generation = 0;
        leaf_cert = decoded_leaf
            .tls_serialize_detached()
            .expect("zero-generation leaf cert should encode");
        let credential = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
            device_identity_certificate_bytes: device_cert,
            mls_leaf_certificate_bytes: leaf_cert,
        })
        .expect("chain should encode");

        let error = unverified_identity_from_facets_mls_credential_chain(&credential).unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::AuthorityGenerationRejected
        );
    }

    #[test]
    fn unverified_identity_rejects_cross_certificate_mismatch() {
        let (_credential_a, _context_a, device_cert_a, _leaf_cert_a) = chain_for_generation(1);
        let (_credential_b, _context_b, _device_cert_b, leaf_cert_b) = chain_for_generation(1);
        let mixed = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
            device_identity_certificate_bytes: device_cert_a,
            mls_leaf_certificate_bytes: leaf_cert_b,
        })
        .expect("mixed chain should encode");

        let error = unverified_identity_from_facets_mls_credential_chain(&mixed).unwrap_err();
        assert_eq!(error, FacetsMlsCertificateError::FieldInconsistency);
    }

    #[test]
    fn unverified_identity_rejects_malformed_chain_encoding() {
        let malformed_outer_chain = [0_u8, FACETS_MLS_CERTIFICATE_SCHEMA_VERSION as u8];

        let error = unverified_identity_from_facets_mls_credential_chain(&malformed_outer_chain)
            .unwrap_err();
        assert_eq!(
            error,
            FacetsMlsCertificateError::TlsCodec(
                TlsCodecFailureSite::CredentialCertificateCredentialChainDecoding,
                TlsCodecFailure::EndOfStream
            )
        );
    }

    #[test]
    fn unsupported_version_is_rejected_before_full_decode() {
        let (mut credential, context, _device_cert, _leaf_cert) = chain_for_generation(1);
        credential[1] = 2;
        let error = verify_facets_mls_credential_chain(&credential, &context).unwrap_err();
        assert_eq!(error, FacetsMlsCertificateError::UnsupportedVersion);
    }
}
