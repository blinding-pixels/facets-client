use super::{
    validate_openmls_key_package_facets_credential_chain, ClaimedInviteGauntletAdmissionProof,
    FacetsMlsCredentialChainValidationContext, LocalRuntimeStore, NewOpenMlsKeyPackageState,
    SecurityFailure, StoredInviteAuthorityRecord,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;

pub(super) fn validate_invite_key_package_chain_against_pin(
    store: &mut dyn LocalRuntimeStore,
    invite: &StoredInviteAuthorityRecord,
    proof: &ClaimedInviteGauntletAdmissionProof,
) -> Result<(), SecurityFailure> {
    invite
        .claimed_by_participant_id
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    invite
        .claimed_by_device_id
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let (Some(device_binding_id), Some(key_package_bytes), Some(claimed_signing_public_key)) = (
        invite.claimed_by_device_binding_id.clone(),
        invite.key_package_bytes.as_deref(),
        invite.claimed_by_device_signing_public_key.as_deref(),
    ) else {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    };
    let account_id = invite
        .intended_recipient_binding
        .account_subject
        .clone()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    store
        .ensure_trust_dependent_operations_allowed(
            &invite.inviter_binding.account_subject,
            &account_id,
        )
        .map_err(|refusal| match refusal {
            facets_store::TrustDependentOperationsRefusal::PinQuarantined => {
                SecurityFailure::new(crate::SecurityFailureCode::TrustPinQuarantined)
            }
            facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(_) => {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
    validate_key_package_facets_chain_with_anchor(
        key_package_bytes,
        claimed_signing_public_key,
        &account_id,
        &device_binding_id,
        None,
        proof.pinned_account_binding_public_key.clone(),
        proof.pinned_authority_generation,
        crate::SecurityFailureCode::InviteInvalid,
    )
}

pub(super) fn validate_invite_sibling_key_packages_against_pin(
    invite: &StoredInviteAuthorityRecord,
    siblings: &[facets_store::InvitedSiblingDevice],
    proof: &ClaimedInviteGauntletAdmissionProof,
) -> Result<(), SecurityFailure> {
    let account_id = invite
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let mut bindings = std::collections::BTreeSet::new();
    for sibling in siblings {
        if !bindings.insert(sibling.device_binding_id.as_str())
            || invite.claimed_by_device_binding_id.as_deref()
                == Some(sibling.device_binding_id.as_str())
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        validate_key_package_facets_chain_with_anchor(
            &sibling.key_package_bytes,
            &sibling.signing_public_key,
            account_id,
            &sibling.device_binding_id,
            None,
            proof.pinned_account_binding_public_key.clone(),
            proof.pinned_authority_generation,
            crate::SecurityFailureCode::InviteInvalid,
        )?;
    }
    Ok(())
}

pub(crate) fn validate_key_package_facets_chain_with_anchor(
    key_package_bytes: &[u8],
    expected_signing_public_key: &[u8],
    expected_account_id: &str,
    expected_device_binding_id: &str,
    expected_participant_id: Option<&str>,
    expected_account_binding_public_key: Vec<u8>,
    current_authority_generation: u64,
    denial_reason: crate::SecurityFailureCode,
) -> Result<(), SecurityFailure> {
    validate_openmls_key_package_facets_credential_chain(
        key_package_bytes,
        &FacetsMlsCredentialChainValidationContext {
            expected_account_binding_public_key,
            expected_account_id: expected_account_id.to_string(),
            expected_device_id: None,
            expected_device_binding_id: expected_device_binding_id.to_string(),
            expected_participant_id: expected_participant_id.map(str::to_string),
            expected_mls_leaf_signing_public_key: expected_signing_public_key.to_vec(),
            current_authority_generation,
        },
    )
    .map(|_| ())
    .map_err(|error| {
        SecurityFailure::with_deferred_diagnostic(
            denial_reason,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            ),
        )
    })
}

pub(super) fn validate_claimed_invite_authority_inputs_within_security_engine(
    current_authority: &facets_store::SyncStreamAuthorityState,
    invite: &StoredInviteAuthorityRecord,
) -> Result<(), SecurityFailure> {
    validate_inviter_binding_is_active(current_authority, invite)?;
    let claimant_account_subject = invite
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let claimant_participant_id = invite
        .claimed_by_participant_id
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let claimant_device_id = invite
        .claimed_by_device_id
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let claimant_device_binding_id = invite
        .claimed_by_device_binding_id
        .as_deref()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    if invite.claimed_by_device_signing_public_key.is_none() || invite.key_package_bytes.is_none() {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    if current_authority.participants.iter().any(|participant| {
        participant.participant_id == claimant_participant_id
            || (participant.account_subject == claimant_account_subject
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_participant_is_active_at(participant, current_authority.accepted_epoch))
    }) || current_authority.devices.iter().any(|device| {
        (device.device_id == claimant_device_id
            || device.device_binding_id == claimant_device_binding_id)
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_device_is_active_at(device, current_authority.accepted_epoch)
    }) {
        return Err(SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid));
    }
    Ok(())
}

pub(super) fn validate_claimed_invite_processing_verifier(
    invite: &StoredInviteAuthorityRecord,
) -> Result<(), SecurityFailure> {
    if invite
        .intended_recipient_binding
        .claim_handle
        .as_deref()
        .is_some()
        && invite.claimant_identity_assertion_bytes.is_none()
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    Ok(())
}

pub(super) fn validate_inviter_binding_is_active(
    current_authority: &facets_store::SyncStreamAuthorityState,
    invite: &StoredInviteAuthorityRecord,
) -> Result<(), SecurityFailure> {
    current_authority
        .participants
        .iter()
        .any(|participant| {
            participant.participant_id == invite.inviter_binding.participant_id
                && participant.account_subject == invite.inviter_binding.account_subject
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_participant_is_active_at(participant, current_authority.accepted_epoch)
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::can_assign_role(participant.role, invite.role)
        })
        .then_some(())
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::OwnerAuthorityRequired))
}

pub(super) fn validate_current_inviter_processing_binding(
    current_authority: &facets_store::SyncStreamAuthorityState,
    binding: &RuntimeAccountBinding,
    current_device_binding_id: &str,
) -> Result<(), SecurityFailure> {
    let current_device = current_authority
        .devices
        .iter()
        .find(|device| {
            device.device_binding_id == current_device_binding_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_device_is_active_at(device, current_authority.accepted_epoch)
        })
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::OwnerAuthorityRequired))?;
    if !current_authority.participants.iter().any(|participant| {
        participant.participant_id == current_device.participant_id
            && participant.account_subject == binding.account_id
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_participant_is_active_at(participant, current_authority.accepted_epoch)
    }) {
        return Err(SecurityFailure::new(crate::SecurityFailureCode::OwnerAuthorityRequired));
    }
    Ok(())
}

pub(crate) fn persist_openmls_key_package_state_for_current_device(
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_id: &str,
    device_binding_id: &str,
    mls_leaf_signing_public_key: &[u8],
    key_package_bytes: &[u8],
    provider_state_bytes: &[u8],
) -> Result<(), SecurityFailure> {
    if device_id.trim().is_empty()
        || device_binding_id.trim().is_empty()
        || mls_leaf_signing_public_key.is_empty()
        || key_package_bytes.is_empty()
        || provider_state_bytes.is_empty()
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    store
        .save_openmls_key_package_state(NewOpenMlsKeyPackageState {
            account_subject: binding.account_id.clone(),
            device_id: device_id.to_string(),
            device_binding_id: device_binding_id.to_string(),
            mls_leaf_signing_public_key: mls_leaf_signing_public_key.to_vec(),
            key_package_bytes: key_package_bytes.to_vec(),
            provider_state_bytes: facets_crypto::Zeroizing::new(provider_state_bytes.to_vec()),
        })
        .map(|_| ())
        .map_err(|error| {
            let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
            SecurityFailure::with_deferred_cause(
                crate::SecurityFailureCode::StoreUnavailable,
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_CURRENT_DEVICE_KEY_PACKAGE_SAVE,
                diagnostic_error.diagnostic_class(),
                diagnostic_error.diagnostic_retryable(),
            )
            .with_store_access_error_cause(diagnostic_error)
        })
}
