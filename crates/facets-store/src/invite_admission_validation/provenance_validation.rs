use crate::{
    validate_account_subject, validate_space_id, AuthorityGrantSourceKind, InviteAdmissionError,
    NewAuthorityGrantProvenanceRecord,
};

use super::terminal_state_validation::{
    validate_authority_event_id, validate_identifier, validate_optional_frontier,
    validate_optional_identifier,
};

pub(crate) fn validate_authority_grant_provenance_record(
    record: &NewAuthorityGrantProvenanceRecord,
) -> Result<(), InviteAdmissionError> {
    validate_identifier(&record.source_record_id)?;
    validate_authority_event_id(&record.source_authority_event_id)?;
    validate_space_id(&record.space_id).map_err(InviteAdmissionError::from)?;
    validate_account_subject(&record.minted_account_subject).map_err(InviteAdmissionError::from)?;
    validate_identifier(&record.authorized_by_participant_id)?;
    validate_identifier(&record.authorized_by_device_id)?;
    if record.accepted_epoch == 0 {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    match record.source_kind {
        AuthorityGrantSourceKind::InviteClaim => {
            let Some(claim_authority_event_id) = record.claim_authority_event_id.as_deref() else {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            };
            validate_authority_event_id(claim_authority_event_id)?;
            if claim_authority_event_id == record.source_authority_event_id {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            }
            let Some(trust_pin_entry_id) = record.trust_pin_entry_id.as_deref() else {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            };
            validate_identifier(trust_pin_entry_id)?;
            match record.trust_grade_at_approval.as_deref() {
                Some("provider-asserted" | "manually-verified") => {}
                _ => return Err(InviteAdmissionError::AuthorityEventConflict),
            }
            match record.authority_generation_at_approval {
                Some(generation) if generation > 0 => {}
                _ => return Err(InviteAdmissionError::AuthorityEventConflict),
            }
        }
        AuthorityGrantSourceKind::DeviceAdmissionApproval => {
            if record.claim_authority_event_id.is_some() {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            }
            match (
                record.trust_pin_entry_id.as_deref(),
                record.trust_grade_at_approval.as_deref(),
                record.authority_generation_at_approval,
            ) {
                (None, None, None) => {}
                (
                    Some(entry_id),
                    Some("provider-asserted" | "manually-verified"),
                    Some(generation),
                ) if generation > 0 => {
                    validate_identifier(entry_id)?;
                }
                _ => return Err(InviteAdmissionError::AuthorityEventConflict),
            }
        }
    }
    match (
        record.minted_participant_id.as_deref(),
        record.minted_device_id.as_deref(),
    ) {
        (None, None) => return Err(InviteAdmissionError::AuthorityEventConflict),
        (participant_id, device_id) => {
            validate_optional_identifier(participant_id)?;
            validate_optional_identifier(device_id)?;
        }
    }
    let Some(authority_frontier_id) = record.authority_frontier_id.as_deref() else {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    };
    validate_authority_event_id(authority_frontier_id)?;
    validate_optional_frontier(&record.device_sequence_frontier)?;
    Ok(())
}
