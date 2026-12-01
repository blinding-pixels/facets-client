use crate::SpaceRefusalReasonDto;

use super::{
    AcceptSpaceInviteResponseDto, AcceptSpaceInviteStatusDto, SpaceMembershipMutationResultDto,
    SpaceMembershipMutationStatusDto, SpaceProjectMutationStatus, SpaceProjectMutationStatusDto,
};

pub(super) fn space_project_mutation_status(
    status: SpaceProjectMutationStatus,
) -> SpaceProjectMutationStatusDto {
    match status {
        SpaceProjectMutationStatus::Applied => SpaceProjectMutationStatusDto::Applied,
        SpaceProjectMutationStatus::Replayed => SpaceProjectMutationStatusDto::Replayed,
        SpaceProjectMutationStatus::Denied => SpaceProjectMutationStatusDto::Denied,
        SpaceProjectMutationStatus::Unavailable => SpaceProjectMutationStatusDto::Unavailable,
    }
}

impl SpaceMembershipMutationResultDto {
    pub fn requests_sync(&self) -> bool {
        matches!(
            self.status,
            SpaceMembershipMutationStatusDto::Applied
                | SpaceMembershipMutationStatusDto::Replayed
                | SpaceMembershipMutationStatusDto::Pending
        )
    }
}

pub(super) fn collapse_invite_accept_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> crate::AcceptSpaceInviteUnavailableReasonDto {
    use crate::AcceptSpaceInviteUnavailableReasonDto as Reason;
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    match reason {
        Class::ACCOUNT_BINDING_REQUIRED
        | Class::ACCOUNT_VERIFICATION_REQUIRED
        | Class::ACCOUNT_VERIFICATION_UNAVAILABLE => Reason::AccountVerificationRequired,
        Class::LOCAL_STORE_LOCKED => Reason::LocalStoreLocked,
        Class::LOCAL_STORE_NOT_OPEN => Reason::LocalStoreNotOpen,
        Class::INVITE_EXPIRED => Reason::InviteExpired,
        Class::INVITE_REVOKED => Reason::InviteRevoked,
        Class::INVITE_MATERIAL_REQUIRED => Reason::InviteMaterialRequired,
        Class::WORKSPACE_GRANT_REQUIRED => Reason::SpaceGrantRequired,
        Class::SPACE_AUTHORITY_UNAVAILABLE => Reason::SpaceAuthorityUnavailable,
        Class::CONNECTION_REQUIRED => Reason::ConnectionRequired,
        _ => Reason::InviteUnavailable,
    }
}

pub(super) fn refused_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
    refusal: crate::errors::SpaceAuthorityRefusal,
) -> SpaceMembershipMutationResultDto {
    match refusal {
        crate::errors::SpaceAuthorityRefusal::Denied(reason) => {
            denied_space_mutation_result(client_mutation_id, mutation_kind, reason)
        }
        crate::errors::SpaceAuthorityRefusal::Unavailable(reason) => {
            unavailable_space_mutation_result(client_mutation_id, mutation_kind, reason)
        }
    }
}

pub(super) fn applied_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    SpaceMembershipMutationResultDto {
        status: SpaceMembershipMutationStatusDto::Applied,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: None,
        denial_reason: None,
    }
}

pub(super) fn replayed_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    SpaceMembershipMutationResultDto {
        status: SpaceMembershipMutationStatusDto::Replayed,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: None,
        denial_reason: None,
    }
}

pub(super) fn pending_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    SpaceMembershipMutationResultDto {
        status: SpaceMembershipMutationStatusDto::Pending,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: None,
        denial_reason: None,
    }
}

pub(super) fn unavailable_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
    reason: SpaceRefusalReasonDto,
) -> SpaceMembershipMutationResultDto {
    SpaceMembershipMutationResultDto {
        status: SpaceMembershipMutationStatusDto::Unavailable,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: Some(reason),
        denial_reason: None,
    }
}

pub(super) fn denied_space_mutation_result(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
    reason: SpaceRefusalReasonDto,
) -> SpaceMembershipMutationResultDto {
    SpaceMembershipMutationResultDto {
        status: SpaceMembershipMutationStatusDto::Denied,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: None,
        denial_reason: Some(reason),
    }
}

pub(super) fn unavailable_accept_space_invite_result(
    reason: Option<facets_runtime::RuntimeDiagnosticErrorClass>,
) -> AcceptSpaceInviteResponseDto {
    AcceptSpaceInviteResponseDto {
        admission: None,
        status: AcceptSpaceInviteStatusDto::Unavailable,
        unavailable_reason: reason.map(collapse_invite_accept_unavailable_reason),
    }
}

#[cfg(test)]
mod membership_result_tests {
    use super::*;
    use crate::spaces_read_model::membership_commands::membership_outcome_result;
    use facets_runtime::SpaceMembershipMutationOutcome;

    #[test]
    fn durable_pending_membership_candidate_requests_sync_without_claiming_application() {
        let result = membership_outcome_result(
            SpaceMembershipMutationOutcome::Pending,
            Some("mutation-a".to_string()),
            "spaces.remove-member",
        );

        assert_eq!(result.status, SpaceMembershipMutationStatusDto::Pending);
        assert_eq!(result.unavailable_reason, None);
        assert!(result.requests_sync());
    }
}
