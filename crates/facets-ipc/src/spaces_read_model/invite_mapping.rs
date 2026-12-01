use super::read_queries::invite_role_from_runtime;
use super::result_mapping::*;
use super::{
    AcceptSpaceInviteAdmissionDto, AcceptSpaceInviteRequest, AcceptSpaceInviteRequestDto,
    AcceptSpaceInviteResponseDto, AcceptSpaceInviteStatusDto, FacetsRuntime, OpaqueStoreErrorDto,
    PendingSpaceInvite, ProcessingSpaceInvite, RecipientClaimedInviteProcessingDto,
    RecipientClaimedInviteProcessingStateDto, RecipientInviteStateDto,
    RecipientPendingSpaceInviteDto, RuntimeCommandStatus,
};

pub fn accept_space_invite(
    runtime: &FacetsRuntime,
    request: AcceptSpaceInviteRequestDto,
) -> AcceptSpaceInviteResponseDto {
    accept_space_invite_with_authority_fingerprint(runtime, request, None)
}

pub fn accept_space_invite_for_local_bridge(
    runtime: &FacetsRuntime,
    request: AcceptSpaceInviteRequestDto,
    expected_authority_fingerprint: &str,
) -> AcceptSpaceInviteResponseDto {
    accept_space_invite_with_authority_fingerprint(
        runtime,
        request,
        Some(expected_authority_fingerprint),
    )
}

pub(super) fn accept_space_invite_with_authority_fingerprint(
    runtime: &FacetsRuntime,
    request: AcceptSpaceInviteRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> AcceptSpaceInviteResponseDto {
    let request = AcceptSpaceInviteRequest {
        invite_id: request.invite_id,
    };
    let report = match expected_authority_fingerprint {
        Some(expected) => runtime
            .invites()
            .accept_pending_space_invite_for_local_bridge(request, expected),
        None => runtime
            .invites()
            .accept_pending_space_invite_resolving_origin(request),
    };
    match report.command.status {
        RuntimeCommandStatus::Applied => AcceptSpaceInviteResponseDto {
            status: AcceptSpaceInviteStatusDto::Applied,
            unavailable_reason: None,
            admission: report.admission.map(accept_space_invite_admission_dto),
        },
        RuntimeCommandStatus::Unavailable => {
            unavailable_accept_space_invite_result(report.command.reason)
        }
    }
}

fn accept_space_invite_admission_dto(
    admission: facets_runtime::RecipientInviteAdmission,
) -> AcceptSpaceInviteAdmissionDto {
    match admission {
        facets_runtime::RecipientInviteAdmission::PreAdmitted => {
            AcceptSpaceInviteAdmissionDto::PreAdmitted
        }
        facets_runtime::RecipientInviteAdmission::Claimed => AcceptSpaceInviteAdmissionDto::Claimed,
        facets_runtime::RecipientInviteAdmission::AcceptOnAdmittedDevice { .. } => {
            AcceptSpaceInviteAdmissionDto::AcceptOnAdmittedDevice
        }
        facets_runtime::RecipientInviteAdmission::SentToOldDevice => {
            AcceptSpaceInviteAdmissionDto::SentToOldDevice
        }
    }
}

pub(super) fn pending_space_invite_dto(
    invite: PendingSpaceInvite,
) -> Result<RecipientPendingSpaceInviteDto, OpaqueStoreErrorDto> {
    Ok(RecipientPendingSpaceInviteDto {
        invite_id: invite.invite_id,
        space_id: invite.space_id,
        rejoining: invite.rejoining,
        display_space_name: invite.display_space_name,
        role: invite_role_from_runtime(&invite.role)?,
        inviter_display_name: invite.inviter_display_name,
        expires_at_unix_ms: invite.expires_at_unix_ms,
        invite_state: recipient_invite_state_dto(invite.invite_state),
    })
}

pub(super) fn processing_space_invite_dto(
    invite: ProcessingSpaceInvite,
) -> Result<RecipientClaimedInviteProcessingDto, OpaqueStoreErrorDto> {
    Ok(RecipientClaimedInviteProcessingDto {
        invite_id: invite.invite_id,
        space_id: invite.space_id,
        display_space_name: invite.display_space_name,
        inviter_display_name: invite.inviter_display_name,
        role: invite_role_from_runtime(&invite.role)?,
        accepted_at_unix_ms: invite.accepted_at_unix_ms,
        expires_at_unix_ms: invite.expires_at_unix_ms,
        processing_state: match invite.processing_state.as_str() {
            "processed" => RecipientClaimedInviteProcessingStateDto::Processed,
            "unavailable" => RecipientClaimedInviteProcessingStateDto::Unavailable,
            "expired" => RecipientClaimedInviteProcessingStateDto::Expired,
            "denied" => RecipientClaimedInviteProcessingStateDto::Denied,
            "superseded" => RecipientClaimedInviteProcessingStateDto::Superseded,
            "cancelled" => RecipientClaimedInviteProcessingStateDto::Cancelled,
            "space-closed" => RecipientClaimedInviteProcessingStateDto::SpaceClosed,
            "sent-to-old-device" => RecipientClaimedInviteProcessingStateDto::SentToOldDevice,
            _ => RecipientClaimedInviteProcessingStateDto::WaitingForAuthority,
        },
        invite_state: recipient_invite_state_dto(invite.invite_state),
    })
}

fn recipient_invite_state_dto(state: facets_store::InviteState) -> RecipientInviteStateDto {
    match state {
        facets_store::InviteState::Pending => RecipientInviteStateDto::Pending,
        facets_store::InviteState::PreAdmitted => RecipientInviteStateDto::PreAdmitted,
        facets_store::InviteState::Claimed => RecipientInviteStateDto::Claimed,
        facets_store::InviteState::Revoked => RecipientInviteStateDto::Revoked,
        facets_store::InviteState::Expired => RecipientInviteStateDto::Expired,
        facets_store::InviteState::Denied => RecipientInviteStateDto::Denied,
        facets_store::InviteState::Superseded => RecipientInviteStateDto::Superseded,
        facets_store::InviteState::SpaceClosed => RecipientInviteStateDto::SpaceClosed,
        facets_store::InviteState::SentToOldDevice => RecipientInviteStateDto::SentToOldDevice,
    }
}
