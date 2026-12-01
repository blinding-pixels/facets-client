use crate::validation::required_text_is_invalid;
use crate::{AdmissionState, InviteAdmissionError, InviteState};

pub(crate) fn validate_authority_event_id(event_id: &str) -> Result<(), InviteAdmissionError> {
    validate_identifier(event_id)
}

pub(crate) fn identifier_is_valid(value: &str) -> bool {
    !required_text_is_invalid(value) && value.trim() == value
}

pub(crate) fn validate_identifier(value: &str) -> Result<(), InviteAdmissionError> {
    if !identifier_is_valid(value) {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    Ok(())
}

pub(crate) fn validate_optional_identifier(
    value: Option<&str>,
) -> Result<(), InviteAdmissionError> {
    if let Some(value) = value {
        validate_identifier(value)?;
    }
    Ok(())
}

pub(crate) fn validate_optional_frontier(
    value: &Option<String>,
) -> Result<(), InviteAdmissionError> {
    if let Some(value) = value.as_deref() {
        validate_identifier(value)?;
    }
    Ok(())
}

pub(crate) fn is_terminal_invite_state(state: InviteState) -> bool {
    matches!(
        state,
        InviteState::Claimed
            | InviteState::PreAdmitted
            | InviteState::Revoked
            | InviteState::Expired
            | InviteState::Denied
            | InviteState::Superseded
            | InviteState::SpaceClosed
            | InviteState::SentToOldDevice
    )
}

pub(crate) fn is_terminal_admission_state(state: AdmissionState) -> bool {
    matches!(
        state,
        AdmissionState::Approved
            | AdmissionState::Revoked
            | AdmissionState::Expired
            | AdmissionState::Denied
    )
}

pub(crate) fn map_invite_terminal(state: InviteState) -> InviteAdmissionError {
    match state {
        InviteState::Revoked | InviteState::SpaceClosed | InviteState::SentToOldDevice => {
            InviteAdmissionError::InviteRevoked
        }
        InviteState::Expired => InviteAdmissionError::InviteExpired,
        InviteState::Denied => InviteAdmissionError::InviteDenied,
        InviteState::Superseded => InviteAdmissionError::InviteSuperseded,
        InviteState::Claimed | InviteState::PreAdmitted | InviteState::Pending => {
            InviteAdmissionError::InviteInvalid {
                cause: crate::InviteInvalidCause::MapInviteTerminalRefusal1,
            }
        }
    }
}

pub(crate) fn map_admission_terminal(state: AdmissionState) -> InviteAdmissionError {
    match state {
        AdmissionState::Revoked => InviteAdmissionError::DeviceAdmissionRevoked,
        AdmissionState::Expired => InviteAdmissionError::DeviceAdmissionExpired,
        AdmissionState::Denied => InviteAdmissionError::DeviceAdmissionDenied,
        AdmissionState::Approved | AdmissionState::Pending => {
            InviteAdmissionError::DeviceAdmissionDenied
        }
    }
}
