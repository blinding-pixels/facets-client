use crate::validation::required_text_is_invalid;
use crate::{
    bind_device_admission_approval_canonical_payload,
    bind_device_admission_request_canonical_payload, validate_account_subject,
    validate_device_binding_id, validate_space_id, InviteAdmissionError,
    NewDeviceAdmissionApprovalRecord, NewDeviceAdmissionRequestRecord, SpaceMembershipState,
    StoredDeviceAdmissionApprovalRecord, StoredDeviceAdmissionRequestRecord,
    StoredSpaceCapabilitySnapshot, StoredSpaceMemberAuthorityRecord,
};

use super::terminal_state_validation::{validate_authority_event_id, validate_identifier};

pub(crate) fn validate_device_admission_request_record(
    record: &NewDeviceAdmissionRequestRecord,
) -> Result<(), InviteAdmissionError> {
    validate_identifier(&record.request_id)?;
    validate_space_id(&record.space_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(&record.requesting_account_subject)
        .map_err(InviteAdmissionError::from)?;
    validate_identifier(&record.new_device_id)?;
    validate_device_binding_id(&record.new_device_binding_id)
        .map_err(InviteAdmissionError::from)?;
    if required_text_is_invalid(&record.authority_event_id) {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    validate_authority_event_id(&record.authority_event_id)?;
    if record.accepted_epoch == 0
        || record.new_device_signing_public_key.is_empty()
        || record.key_package_bytes.is_empty()
        || required_text_is_invalid(&record.canonical_payload_hash)
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let expected = bind_device_admission_request_canonical_payload(
        &record.request_id,
        &record.space_id,
        &record.requesting_account_subject,
        &record.new_device_id,
        &record.new_device_binding_id,
        &record.new_device_signing_public_key,
        &record.key_package_bytes,
        record.last_known_device_sequence_frontier.as_deref(),
        record.accepted_epoch,
        &record.authority_event_id,
    )?;
    if record.canonical_payload_hash != expected {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    Ok(())
}

pub(crate) fn validate_device_admission_approval_record(
    record: &NewDeviceAdmissionApprovalRecord,
) -> Result<(), InviteAdmissionError> {
    validate_identifier(&record.approval_id)?;
    validate_identifier(&record.request_id)?;
    validate_space_id(&record.space_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(&record.approved_account_subject)
        .map_err(InviteAdmissionError::from)?;
    validate_identifier(&record.new_device_id)?;
    validate_device_binding_id(&record.new_device_binding_id)
        .map_err(InviteAdmissionError::from)?;
    validate_identifier(&record.approver_participant_id)?;
    validate_identifier(&record.approver_device_id)?;
    validate_device_binding_id(&record.approver_device_binding_id)
        .map_err(InviteAdmissionError::from)?;
    if required_text_is_invalid(&record.authority_event_id) {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    validate_authority_event_id(&record.authority_event_id)?;
    if record.accepted_epoch == 0 || record.new_device_signing_public_key.is_empty() {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let expected = bind_device_admission_approval_canonical_payload(
        &record.approval_id,
        &record.request_id,
        &record.space_id,
        &record.approved_account_subject,
        &record.new_device_id,
        &record.new_device_binding_id,
        &record.new_device_signing_public_key,
        &record.approver_participant_id,
        &record.approver_device_id,
        &record.approver_device_binding_id,
        record.approved_device_sequence_frontier.as_deref(),
        record.accepted_epoch,
        &record.authority_event_id,
        &record.actor_binding.participant_id,
        &record.actor_binding.device_id,
        &record.actor_binding.device_binding_id,
        &record.actor_binding.account_subject,
        record.delegation_authority_event_id.as_deref(),
    )?;
    if record.canonical_payload_hash != expected {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    validate_identifier(&record.actor_binding.participant_id)?;
    validate_identifier(&record.actor_binding.device_id)?;
    validate_device_binding_id(&record.actor_binding.device_binding_id)
        .map_err(InviteAdmissionError::from)?;
    validate_account_subject(&record.actor_binding.account_subject)
        .map_err(InviteAdmissionError::from)?;
    Ok(())
}

pub(crate) fn request_binding_matches(
    existing: &StoredDeviceAdmissionRequestRecord,
    record: &NewDeviceAdmissionRequestRecord,
) -> bool {
    existing.request_id == record.request_id
        && existing.space_id == record.space_id
        && existing.requesting_account_subject == record.requesting_account_subject
        && existing.new_device_id == record.new_device_id
        && existing.new_device_binding_id == record.new_device_binding_id
        && existing.new_device_signing_public_key == record.new_device_signing_public_key
        && existing.key_package_bytes == record.key_package_bytes
        && existing.last_known_device_sequence_frontier
            == record.last_known_device_sequence_frontier
        && existing.accepted_epoch == record.accepted_epoch
}

pub(crate) fn approval_binding_matches(
    existing: &StoredDeviceAdmissionApprovalRecord,
    record: &NewDeviceAdmissionApprovalRecord,
) -> bool {
    existing.approval_id == record.approval_id
        && existing.request_id == record.request_id
        && existing.space_id == record.space_id
        && existing.approved_account_subject == record.approved_account_subject
        && existing.new_device_id == record.new_device_id
        && existing.new_device_binding_id == record.new_device_binding_id
        && existing.new_device_signing_public_key == record.new_device_signing_public_key
        && existing.approved_device_sequence_frontier == record.approved_device_sequence_frontier
        && existing.approver_participant_id == record.approver_participant_id
        && existing.approver_device_id == record.approver_device_id
        && existing.approver_device_binding_id == record.approver_device_binding_id
        && existing.actor_binding == record.actor_binding
        && existing.delegation_authority_event_id == record.delegation_authority_event_id
        && existing.accepted_epoch == record.accepted_epoch
}

pub fn find_active_member_for_account(
    snapshot: &StoredSpaceCapabilitySnapshot,
    account_subject: &str,
) -> Result<StoredSpaceMemberAuthorityRecord, InviteAdmissionError> {
    let mut matches = snapshot
        .members
        .iter()
        .filter(|member| {
            member.account_subject == account_subject
                && member.membership_state == SpaceMembershipState::Active
                && member.granted_at_epoch <= snapshot.authority.accepted_epoch
                && member.revoked_at_epoch.is_none_or(|revoked_at_epoch| {
                    revoked_at_epoch > snapshot.authority.accepted_epoch
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    Ok(matches.remove(0))
}
