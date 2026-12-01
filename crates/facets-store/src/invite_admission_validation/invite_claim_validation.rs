use crate::validation::required_text_is_invalid;
use crate::{
    bind_invite_canonical_payload, validate_authority_claim_epoch, validate_device_binding_id,
    validate_space_id, AuthorityClaimEpochMode, InviteAdmissionError, InviteState,
    NewInviteAuthorityRecord, SpaceMembershipState, StoredInviteAuthorityRecord,
    StoredSpaceCapabilitySnapshot,
};

use super::terminal_state_validation::validate_authority_event_id;

pub(crate) fn validate_invite_record(
    record: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    super::validate_identifier(&record.invite_id)?;
    validate_space_id(&record.space_id).map_err(InviteAdmissionError::from)?;
    if required_text_is_invalid(&record.authority_event_id) {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal1,
        });
    }
    validate_authority_event_id(&record.authority_event_id)?;
    if let Some(expected_event_id) = record.expected_joiner_bootstrap_control_event_id.as_deref() {
        validate_authority_event_id(expected_event_id)?;
    }
    if record.accepted_epoch == 0 {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal2,
        });
    }
    if record.inviter_binding.space_id != record.space_id
        || record.inviter_binding.accepted_epoch != record.accepted_epoch
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal3,
        });
    }
    let expected = invite_record_canonical_payload_hash(record)?;
    if record.canonical_payload_hash != expected {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal4,
        });
    }
    if invite_state_carries_claim_material(record.invite_state)
        && record.intended_recipient_binding.account_subject.is_none()
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal5,
        });
    }
    if record.invite_state == InviteState::PreAdmitted
        && !record
            .intended_recipient_binding
            .claim_handle
            .as_deref()
            .is_some_and(|claim_handle| !required_text_is_invalid(claim_handle))
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal6,
        });
    }
    super::validate_identifier(&record.actor_binding.participant_id)?;
    super::validate_identifier(&record.actor_binding.device_id)?;
    validate_device_binding_id(&record.actor_binding.device_binding_id)
        .map_err(InviteAdmissionError::from)?;
    validate_space_id(&record.inviter_binding.space_id).map_err(InviteAdmissionError::from)?;
    if invite_state_carries_claim_material(record.invite_state) {
        let participant_id = record.claimed_by_participant_id.as_deref().ok_or(
            InviteAdmissionError::InviteInvalid {
                cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal7,
            },
        )?;
        let device_id =
            record
                .claimed_by_device_id
                .as_deref()
                .ok_or(InviteAdmissionError::InviteInvalid {
                    cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal8,
                })?;
        let device_binding_id = record.claimed_by_device_binding_id.as_deref().ok_or(
            InviteAdmissionError::InviteInvalid {
                cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal9,
            },
        )?;
        super::validate_identifier(participant_id)?;
        super::validate_identifier(device_id)?;
        validate_device_binding_id(device_binding_id).map_err(InviteAdmissionError::from)?;
        if record.claimed_by_device_signing_public_key.is_none()
            || record.key_package_bytes.is_none()
        {
            return Err(InviteAdmissionError::InviteInvalid {
                cause: crate::InviteInvalidCause::ValidateInviteRecordRefusal10,
            });
        }
    }
    Ok(())
}

pub(crate) fn invite_state_carries_claim_material(state: InviteState) -> bool {
    matches!(state, InviteState::Claimed | InviteState::PreAdmitted)
}

pub(crate) fn invite_state_retains_pruned_claim_binding(state: InviteState) -> bool {
    invite_state_carries_claim_material(state)
        || matches!(state, InviteState::Expired | InviteState::Revoked)
}

pub(crate) fn invite_binding_matches(
    existing: &StoredInviteAuthorityRecord,
    record: &NewInviteAuthorityRecord,
) -> bool {
    let recipient_binding_matches = existing.intended_recipient_binding.claim_handle
        == record.intended_recipient_binding.claim_handle
        && match (
            existing
                .intended_recipient_binding
                .account_subject
                .as_deref(),
            record.intended_recipient_binding.account_subject.as_deref(),
        ) {
            (Some(existing), Some(record)) => existing == record,
            (None, None) => true,
            (None, Some(_)) => true,
            (Some(_), None) => false,
        };
    existing.invite_id == record.invite_id
        && existing.space_id == record.space_id
        && existing.accepted_epoch == record.accepted_epoch
        && existing.inviter_binding == record.inviter_binding
        && existing.actor_binding == record.actor_binding
        && existing.delegation_authority_event_id == record.delegation_authority_event_id
        && recipient_binding_matches
}

pub(crate) fn validate_space_snapshot_for_invite(
    snapshot: &StoredSpaceCapabilitySnapshot,
    invite: &StoredInviteAuthorityRecord,
    mode: AuthorityClaimEpochMode,
) -> Result<(), InviteAdmissionError> {
    if snapshot.authority.space_id != invite.space_id {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal1,
        });
    }
    validate_authority_claim_epoch(snapshot, invite.accepted_epoch, None, mode).map_err(
        |cause| InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ClaimEpoch(cause),
        },
    )?;
    let member = snapshot
        .members
        .iter()
        .find(|member| member.participant_id == invite.inviter_binding.participant_id)
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal3,
        })?;
    if member.membership_state != SpaceMembershipState::Active
        || member.account_subject != invite.inviter_binding.account_subject
        || member.granted_at_epoch > invite.accepted_epoch
        || member
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch <= snapshot.authority.accepted_epoch)
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal4,
        });
    }
    Ok(())
}

pub fn invite_record_canonical_payload_hash(
    record: &crate::NewInviteAuthorityRecord,
) -> Result<String, InviteAdmissionError> {
    bind_invite_canonical_payload(
        &record.invite_id,
        &record.space_id,
        record.role,
        record.accepted_epoch,
        &record.inviter_binding.participant_id,
        &record.inviter_binding.device_id,
        &record.inviter_binding.device_binding_id,
        &record.inviter_binding.account_subject,
        record.intended_recipient_binding.account_subject.as_deref(),
        record.intended_recipient_binding.claim_handle.as_deref(),
        &record.authority_event_id,
        &record.actor_binding.participant_id,
        &record.actor_binding.device_id,
        &record.actor_binding.device_binding_id,
        &record.actor_binding.account_subject,
        record.delegation_authority_event_id.as_deref(),
        record.claimed_by_participant_id.as_deref(),
        record.claimed_by_device_id.as_deref(),
        record.claimed_by_device_binding_id.as_deref(),
        record.claimed_by_device_signing_public_key.as_deref(),
        record.key_package_bytes.as_deref(),
    )
}
