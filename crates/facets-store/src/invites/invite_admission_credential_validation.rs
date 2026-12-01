use crate::InviteAdmissionError;
use facets_crypto::{
    validate_openmls_key_package_facets_credential_chain, FacetsMlsCredentialChainValidationContext,
};

pub(crate) struct AdmissionKeyPackageCredentialValidation<'a> {
    pub key_package_bytes: &'a [u8],
    pub expected_signing_public_key: &'a [u8],
    pub expected_account_binding_public_key: Vec<u8>,
    pub expected_account_id: &'a str,
    pub expected_device_binding_id: &'a str,
    pub expected_participant_id: Option<&'a str>,
    pub current_authority_generation: u64,
}

pub(crate) fn validate_admission_key_package_credential_chain(
    validation: AdmissionKeyPackageCredentialValidation<'_>,
    denial_error: fn(facets_crypto::EnvelopeCryptoError) -> InviteAdmissionError,
) -> Result<(), InviteAdmissionError> {
    validate_openmls_key_package_facets_credential_chain(
        validation.key_package_bytes,
        &FacetsMlsCredentialChainValidationContext {
            expected_account_binding_public_key: validation.expected_account_binding_public_key,
            expected_account_id: validation.expected_account_id.to_string(),
            expected_device_id: None,
            expected_device_binding_id: validation.expected_device_binding_id.to_string(),
            expected_participant_id: validation.expected_participant_id.map(str::to_string),
            expected_mls_leaf_signing_public_key: validation.expected_signing_public_key.to_vec(),
            current_authority_generation: validation.current_authority_generation,
        },
    )
    .map(|_| ())
    .map_err(denial_error)
}

pub fn device_admission_generation_window(current_authority_generation: u64) -> [u64; 2] {
    [
        current_authority_generation,
        current_authority_generation.saturating_add(1),
    ]
}
