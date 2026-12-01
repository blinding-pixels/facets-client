use super::{InviteClaimRequest, SecurityFailure};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_crypto::{
    email_claim_handle_for_address, CrossAccountClaimPackageIssueRequest,
    DeliveredInviteEnvelopePackage, InviteEnvelopeLifecycleState, OpenMlsDeviceSigningKeyPair,
    OpenMlsKeyPackageMaterial, VerifiedIdentityAssertion, VerifiedSignedInviteEnvelope,
};
use facets_store::{StoredInviteAuthorityRecord, StoredOpenMlsKeyPackageState};

pub(super) fn parse_delivered_invite_package(
    package_bytes: &[u8],
) -> Result<DeliveredInviteEnvelopePackage, SecurityFailure> {
    facets_crypto::parse_delivered_invite_envelope_package(package_bytes).map_err(|error| {
        SecurityFailure::with_deferred_diagnostic(
            crate::SecurityFailureCode::InviteInvalid,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                crate::diagnostics::runtime_delivered_invite_material_error_class(&error),
                false,
            ),
        )
    })
}

pub(crate) fn delivered_package_matches_invite_id(
    package: &DeliveredInviteEnvelopePackage,
    invite_id: &str,
) -> bool {
    package.envelope_id == invite_id
}

pub(crate) fn delivered_package_matches_claim_secret(
    package: &DeliveredInviteEnvelopePackage,
    claim_secret_preimage: &[u8],
) -> bool {
    package.claim_secret_preimage == claim_secret_preimage
}

pub(crate) fn claimed_invite_matches_recipient_binding(
    invite: &StoredInviteAuthorityRecord,
    account_subject: &str,
    device_id: &str,
    device_binding_id: &str,
) -> bool {
    invite.intended_recipient_binding.account_subject.as_deref() == Some(account_subject)
        && invite.claimed_by_device_id.as_deref() == Some(device_id)
        && invite.claimed_by_device_binding_id.as_deref() == Some(device_binding_id)
}

pub(crate) fn delivered_material_matches_request(
    stored_package_bytes: &[u8],
    request_package_bytes: &[u8],
) -> bool {
    stored_package_bytes == request_package_bytes
}

pub(crate) fn openmls_key_package_content_identity_for_acceptance(
    key_package_bytes: &[u8],
) -> Result<String, SecurityFailure> {
    facets_store::openmls_key_package_content_identity(key_package_bytes).map_err(|error| {
        let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
        SecurityFailure::with_deferred_cause(
            crate::SecurityFailureCode::InviteInvalid,
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SECURITY_RECIPIENT_KEY_PACKAGE_CONTENT_IDENTITY,
            diagnostic_error.diagnostic_class(),
            diagnostic_error.diagnostic_retryable(),
        )
        .with_store_access_error_cause(diagnostic_error)
    })
}

pub(crate) fn durable_acceptance_intent_matches(
    package_bytes: &[u8],
    invite: &StoredInviteAuthorityRecord,
    key_package_state: &StoredOpenMlsKeyPackageState,
    account_subject: &str,
    device_id: &str,
    device_binding_id: &str,
) -> Result<bool, SecurityFailure> {
    Ok(
        existing_claim_package_matches_invite(package_bytes, invite)?
            && key_package_state.account_subject == account_subject
            && key_package_state.device_id == device_id
            && key_package_state.device_binding_id == device_binding_id
            && invite.key_package_bytes.as_deref()
                == Some(key_package_state.key_package_bytes.as_slice())
            && invite.claimed_by_device_signing_public_key.as_deref()
                == Some(key_package_state.mls_leaf_signing_public_key.as_slice()),
    )
}

pub(crate) fn pending_invite_matches_recipient_account(
    invite: &StoredInviteAuthorityRecord,
    account_subject: &str,
) -> bool {
    invite
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .is_none_or(|recipient| recipient == account_subject)
}

pub(crate) fn verified_claimant_matches_account(
    assertion: &VerifiedIdentityAssertion,
    account_subject: &str,
) -> bool {
    assertion.facets_account_id == account_subject
}

pub(crate) fn verified_claimant_matches_invite_claim(
    assertion: &VerifiedIdentityAssertion,
    invite: &StoredInviteAuthorityRecord,
) -> bool {
    invite
        .intended_recipient_binding
        .claim_handle
        .as_deref()
        .is_none_or(|claim_handle| {
            email_claim_handle_for_address(&assertion.verified_email) == claim_handle
        })
}

pub(crate) fn verified_claimant_matches_authority_generation(
    assertion: &VerifiedIdentityAssertion,
    authority_generation: u64,
) -> bool {
    assertion.authority_generation == authority_generation
}

pub(crate) fn verified_claimant_email_handle(assertion: &VerifiedIdentityAssertion) -> String {
    email_claim_handle_for_address(&assertion.verified_email)
}

pub(super) fn existing_claim_package_matches_invite(
    package_bytes: &[u8],
    invite: &StoredInviteAuthorityRecord,
) -> Result<bool, SecurityFailure> {
    let package =
        facets_crypto::parse_cross_account_claim_package(package_bytes).map_err(|error| {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::InviteInvalid,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_FETCH,
                    crate::diagnostics::runtime_cross_account_claim_package_error_class(&error),
                    false,
                ),
            )
        })?;
    Ok(package.envelope_id == invite.invite_id
        && invite.key_package_bytes.as_deref()
            == Some(package.claimant_key_package_bytes.as_slice())
        && invite.claimant_identity_assertion_bytes.as_deref()
            == Some(package.claimant_identity_assertion_bytes.as_slice()))
}

pub(crate) fn validate_recipient_claim_lifecycle(
    envelope: &VerifiedSignedInviteEnvelope,
    lifecycle_state: InviteEnvelopeLifecycleState,
    claim_secret_preimage: &[u8],
    now_unix_ms: u64,
) -> Result<(), SecurityFailure> {
    facets_crypto::validate_invite_envelope_claim_lifecycle(
        envelope,
        lifecycle_state,
        claim_secret_preimage,
        now_unix_ms,
    )
    .map_err(|error| {
        SecurityFailure::with_deferred_diagnostic(
            crate::SecurityFailureCode::InviteInvalid,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::CLAIM_LIFECYCLE,
                crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                false,
            ),
        )
    })
}

pub(crate) fn generate_invite_key_package_material(
    participant_id: &str,
    mls_leaf_signer: &OpenMlsDeviceSigningKeyPair,
    device_identity_certificate_bytes: Vec<u8>,
    mls_leaf_certificate_bytes: Vec<u8>,
    reuse: facets_crypto::KeyPackageReuse,
) -> Result<OpenMlsKeyPackageMaterial, SecurityFailure> {
    facets_crypto::generate_openmls_key_package_material_for_certified_device(
        participant_id,
        mls_leaf_signer,
        device_identity_certificate_bytes,
        mls_leaf_certificate_bytes,
        reuse,
    )
    .map_err(|error| {
        SecurityFailure::with_deferred_cause(
            crate::SecurityFailureCode::InviteInvalid,
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SECURITY_RECIPIENT_KEY_PACKAGE_GENERATE,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        )
    })
}

pub(crate) fn issue_recipient_claim_package(
    device_identity_signer: &OpenMlsDeviceSigningKeyPair,
    envelope_id: String,
    claim_secret_preimage: Vec<u8>,
    claimant_identity_assertion_bytes: Vec<u8>,
    claimant_key_package_bytes: Vec<u8>,
    claimant_authority_generation: u64,
    claimant_profile_key_capsule: Vec<u8>,
) -> Result<Vec<u8>, SecurityFailure> {
    facets_crypto::issue_cross_account_claim_package(
        device_identity_signer,
        CrossAccountClaimPackageIssueRequest {
            envelope_id,
            claim_secret_preimage,
            claimant_identity_assertion_bytes,
            claimant_key_package_bytes,
            claimant_authority_generation,
            claimant_profile_key_capsule,
        },
    )
    .map_err(|error| {
        SecurityFailure::with_deferred_diagnostic(
            crate::SecurityFailureCode::InviteInvalid,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_ISSUANCE,
                crate::diagnostics::runtime_cross_account_claim_package_error_class(&error),
                false,
            ),
        )
    })
}

pub(crate) fn validate_invite_claim_runtime_binding(
    context_account_subject: &str,
    context_device_binding_id: &str,
    binding: &RuntimeAccountBinding,
    request: &InviteClaimRequest,
) -> Result<(), SecurityFailure> {
    if context_account_subject != binding.account_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteRecipientMismatch,
        ));
    }
    if request.claimant_account_subject != binding.account_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteRecipientMismatch,
        ));
    }
    if context_device_binding_id != request.claimant_device_binding_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    Ok(())
}
