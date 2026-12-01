use crate::{
    validate_account_subject, validate_device_binding_id, validate_space_id, InviteAdmissionError,
    SpaceRole,
};
use serde_json::json;

use super::terminal_state_validation::{
    validate_authority_event_id, validate_identifier, validate_optional_identifier,
};

#[allow(
    clippy::too_many_arguments,
    reason = "binds every canonical invite payload field one-to-one against its stored column"
)]
pub fn bind_invite_canonical_payload(
    invite_id: &str,
    space_id: &facets_sync::SpaceId,
    role: SpaceRole,
    accepted_epoch: u64,
    inviter_participant_id: &str,
    inviter_device_id: &str,
    inviter_device_binding_id: &str,
    inviter_account_subject: &str,
    intended_recipient_account_subject: Option<&str>,
    intended_recipient_claim_handle: Option<&str>,
    authority_event_id: &str,
    actor_participant_id: &str,
    actor_device_id: &str,
    actor_device_binding_id: &str,
    actor_account_subject: &str,
    delegation_authority_event_id: Option<&str>,
    claimed_by_participant_id: Option<&str>,
    claimed_by_device_id: Option<&str>,
    claimed_by_device_binding_id: Option<&str>,
    claimed_by_device_signing_public_key: Option<&[u8]>,
    key_package_bytes: Option<&[u8]>,
) -> Result<String, InviteAdmissionError> {
    validate_identifier(invite_id)?;
    validate_space_id(space_id).map_err(InviteAdmissionError::from)?;
    validate_identifier(inviter_participant_id)?;
    validate_identifier(inviter_device_id)?;
    validate_device_binding_id(inviter_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(inviter_account_subject).map_err(InviteAdmissionError::from)?;
    if let Some(intended_recipient_account_subject) = intended_recipient_account_subject {
        validate_account_subject(intended_recipient_account_subject)
            .map_err(InviteAdmissionError::from)?;
    }
    validate_authority_event_id(authority_event_id)?;
    let normalized_claim_handle = normalize_optional_claim_handle(intended_recipient_claim_handle)?;
    if intended_recipient_account_subject.is_none() && normalized_claim_handle.is_none() {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::BindInviteCanonicalPayloadRefusal1,
        });
    }
    validate_identifier(actor_participant_id)?;
    validate_identifier(actor_device_id)?;
    validate_device_binding_id(actor_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(actor_account_subject).map_err(InviteAdmissionError::from)?;
    validate_optional_authority_event_id(delegation_authority_event_id)?;
    if let Some(value) = claimed_by_participant_id {
        validate_identifier(value)?;
    }
    if let Some(value) = claimed_by_device_id {
        validate_identifier(value)?;
    }
    if let Some(value) = claimed_by_device_binding_id {
        validate_device_binding_id(value).map_err(InviteAdmissionError::from)?;
    }
    if claimed_by_device_signing_public_key.is_some_and(|value| value.is_empty())
        || key_package_bytes.is_some_and(|value| value.is_empty())
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::BindInviteCanonicalPayloadRefusal2,
        });
    }
    if accepted_epoch == 0 {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::BindInviteCanonicalPayloadRefusal3,
        });
    }

    hash_payload(json!({
        "inviteId": invite_id,
        "spaceId": space_id,
        "role": role.as_str(),
        "acceptedEpoch": accepted_epoch,
        "inviterParticipantId": inviter_participant_id,
        "inviterDeviceId": inviter_device_id,
        "inviterDeviceBindingId": inviter_device_binding_id,
        "inviterAccountSubject": inviter_account_subject,
        "intendedRecipientAccountSubject": intended_recipient_account_subject,
        "intendedRecipientClaimHandle": normalized_claim_handle,
        "authorityEventId": authority_event_id,
        "actorParticipantId": actor_participant_id,
        "actorDeviceId": actor_device_id,
        "actorDeviceBindingId": actor_device_binding_id,
        "actorAccountSubject": actor_account_subject,
        "delegationAuthorityEventId": delegation_authority_event_id,
        "claimedByParticipantId": claimed_by_participant_id,
        "claimedByDeviceId": claimed_by_device_id,
        "claimedByDeviceBindingId": claimed_by_device_binding_id,
        "claimedByDeviceSigningPublicKey": claimed_by_device_signing_public_key,
        "keyPackageBytes": key_package_bytes,
    }))
}

#[allow(
    clippy::too_many_arguments,
    reason = "binds every canonical approval payload field one-to-one against its stored column"
)]
pub fn bind_device_admission_approval_canonical_payload(
    approval_id: &str,
    request_id: &str,
    space_id: &facets_sync::SpaceId,
    approved_account_subject: &str,
    new_device_id: &str,
    new_device_binding_id: &str,
    new_device_signing_public_key: &[u8],
    approver_participant_id: &str,
    approver_device_id: &str,
    approver_device_binding_id: &str,
    approved_device_sequence_frontier: Option<&str>,
    accepted_epoch: u64,
    authority_event_id: &str,
    actor_participant_id: &str,
    actor_device_id: &str,
    actor_device_binding_id: &str,
    actor_account_subject: &str,
    delegation_authority_event_id: Option<&str>,
) -> Result<String, InviteAdmissionError> {
    validate_identifier(approval_id)?;
    validate_identifier(request_id)?;
    validate_space_id(space_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(approved_account_subject).map_err(InviteAdmissionError::from)?;
    validate_identifier(new_device_id)?;
    validate_device_binding_id(new_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_identifier(approver_participant_id)?;
    validate_identifier(approver_device_id)?;
    validate_device_binding_id(approver_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_authority_event_id(authority_event_id)?;
    validate_optional_identifier(approved_device_sequence_frontier)?;
    validate_identifier(actor_participant_id)?;
    validate_identifier(actor_device_id)?;
    validate_device_binding_id(actor_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(actor_account_subject).map_err(InviteAdmissionError::from)?;
    validate_optional_authority_event_id(delegation_authority_event_id)?;
    if accepted_epoch == 0 {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }

    hash_payload(json!({
        "approvalId": approval_id,
        "requestId": request_id,
        "spaceId": space_id,
        "approvedAccountSubject": approved_account_subject,
        "newDeviceId": new_device_id,
        "newDeviceBindingId": new_device_binding_id,
        "newDeviceSigningPublicKey": new_device_signing_public_key,
        "approverParticipantId": approver_participant_id,
        "approverDeviceId": approver_device_id,
        "approverDeviceBindingId": approver_device_binding_id,
        "approvedDeviceSequenceFrontier": approved_device_sequence_frontier,
        "acceptedEpoch": accepted_epoch,
        "authorityEventId": authority_event_id,
        "actorParticipantId": actor_participant_id,
        "actorDeviceId": actor_device_id,
        "actorDeviceBindingId": actor_device_binding_id,
        "actorAccountSubject": actor_account_subject,
        "delegationAuthorityEventId": delegation_authority_event_id,
    }))
}

pub fn bind_device_admission_request_canonical_payload(
    request_id: &str,
    space_id: &facets_sync::SpaceId,
    requesting_account_subject: &str,
    new_device_id: &str,
    new_device_binding_id: &str,
    new_device_signing_public_key: &[u8],
    key_package_bytes: &[u8],
    last_known_device_sequence_frontier: Option<&str>,
    accepted_epoch: u64,
    authority_event_id: &str,
) -> Result<String, InviteAdmissionError> {
    validate_identifier(request_id)?;
    validate_space_id(space_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(requesting_account_subject).map_err(InviteAdmissionError::from)?;
    validate_identifier(new_device_id)?;
    validate_device_binding_id(new_device_binding_id).map_err(InviteAdmissionError::from)?;
    validate_authority_event_id(authority_event_id)?;
    validate_optional_identifier(last_known_device_sequence_frontier)?;
    if accepted_epoch == 0
        || new_device_signing_public_key.is_empty()
        || key_package_bytes.is_empty()
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }

    hash_payload(json!({
        "requestId": request_id,
        "spaceId": space_id,
        "requestingAccountSubject": requesting_account_subject,
        "newDeviceId": new_device_id,
        "newDeviceBindingId": new_device_binding_id,
        "newDeviceSigningPublicKey": new_device_signing_public_key,
        "keyPackageBytes": key_package_bytes,
        "lastKnownDeviceSequenceFrontier": last_known_device_sequence_frontier,
        "acceptedEpoch": accepted_epoch,
        "authorityEventId": authority_event_id,
    }))
}

fn hash_payload(value: serde_json::Value) -> Result<String, InviteAdmissionError> {
    let encoded =
        serde_json::to_string(&value).map_err(|error| InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::CanonicalPayloadEncode(error.classify()),
        })?;
    Ok(facets_crypto::invite_admission_payload_binding_sha256_hex(
        &encoded,
    ))
}

pub(crate) fn normalize_optional_claim_handle(
    value: Option<&str>,
) -> Result<Option<String>, InviteAdmissionError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if !trimmed.starts_with("email:") {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal1,
        });
    }
    if trimmed.len() <= "email:".len() {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal2,
        });
    }
    let address = &trimmed["email:".len()..];
    if address.contains('\0') {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal3,
        });
    }
    if !address.contains('@') {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal4,
        });
    }
    if address.contains(char::is_whitespace) {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal5,
        });
    }
    Ok(Some(facets_crypto::email_claim_handle_for_address(address)))
}

fn validate_optional_authority_event_id(value: Option<&str>) -> Result<(), InviteAdmissionError> {
    if let Some(value) = value {
        validate_authority_event_id(value)?;
    }
    Ok(())
}
