use facets_runtime::SpaceMembershipMutationOutcome;

use super::result_mapping::*;
use super::{
    CancelSpaceInviteRequest, CancelSpaceInviteRequestDto, DeleteSpaceRequestDto, FacetsRuntime,
    InviteSpaceMemberRequest, InviteSpaceMemberRequestDto, RemoveSpaceMemberRequest,
    RemoveSpaceMemberRequestDto, RetryMembershipActionRequestDto, SpaceMembershipMutationResultDto,
    UpdateSpaceMemberRoleRequest, UpdateSpaceMemberRoleRequestDto,
};

pub fn existing_delete_space_result(
    runtime: &FacetsRuntime,
    request: &DeleteSpaceRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> Option<SpaceMembershipMutationResultDto> {
    match runtime.spaces().existing_space_closure_outcome(
        &facets_runtime::CloseSpaceRequest {
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        },
        expected_authority_fingerprint,
    ) {
        Ok(None) => None,
        Ok(Some(outcome)) => Some(membership_outcome_result(
            outcome,
            Some(request.client_mutation_id.clone()),
            "spaces.delete-space",
        )),
        Err(error) => Some(delete_space_error_result(
            runtime,
            request.client_mutation_id.clone(),
            &error,
        )),
    }
}

pub fn ipc_delete_space(
    runtime: &FacetsRuntime,
    request: DeleteSpaceRequestDto,
    proof: &facets_runtime::RuntimeRecoveryPhraseFreshProof,
    expected_authority_fingerprint: Option<&str>,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    match runtime.spaces().delete_space(
        facets_runtime::DeleteSpaceRequest {
            space_id: request.space_id,
            client_mutation_id: request.client_mutation_id,
        },
        proof,
        expected_authority_fingerprint,
    ) {
        Ok(outcome) => {
            membership_outcome_result(outcome, Some(client_mutation_id), "spaces.delete-space")
        }
        Err(error) => delete_space_error_result(runtime, client_mutation_id, &error),
    }
}

pub fn unavailable_space_deletion_result(
    client_mutation_id: String,
    reason: crate::SpaceRefusalReasonDto,
) -> SpaceMembershipMutationResultDto {
    unavailable_space_mutation_result(Some(client_mutation_id), "spaces.delete-space", reason)
}

pub fn delete_space_error_result(
    runtime: &facets_runtime::FacetsRuntime,
    client_mutation_id: String,
    error: &facets_runtime::RuntimeStoreAccessError,
) -> SpaceMembershipMutationResultDto {
    refused_space_mutation_result(
        Some(client_mutation_id),
        "spaces.delete-space",
        crate::errors::space_authority_refusal(runtime, error),
    )
}

pub fn ipc_invite_space_member(
    runtime: &FacetsRuntime,
    request: InviteSpaceMemberRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> SpaceMembershipMutationResultDto {
    let (client_mutation_id, request) = runtime_invite_request(request);
    let result = runtime
        .spaces_read_model()
        .invite_space_member(request, expected_authority_fingerprint);
    invite_mutation_result(runtime, result, client_mutation_id)
}

pub fn existing_invite_result(
    runtime: &FacetsRuntime,
    request: &InviteSpaceMemberRequestDto,
) -> Option<SpaceMembershipMutationResultDto> {
    let (client_mutation_id, request) = runtime_invite_request(request.clone());
    match runtime
        .spaces_read_model()
        .existing_invite_outcome(&request)
    {
        Ok(None) => None,
        Ok(Some(outcome)) => Some(invite_mutation_result(
            runtime,
            Ok(outcome),
            client_mutation_id,
        )),
        Err(error) => Some(invite_mutation_result(
            runtime,
            Err(error),
            client_mutation_id,
        )),
    }
}

fn runtime_invite_request(
    request: InviteSpaceMemberRequestDto,
) -> (String, InviteSpaceMemberRequest) {
    let client_mutation_id = request.client_mutation_id;
    let request = InviteSpaceMemberRequest {
        space_id: request.space_id,
        email: request.email,
        role: request.role.as_str().to_string(),
        client_mutation_id: client_mutation_id.clone(),
    };
    (client_mutation_id, request)
}

fn invite_mutation_result(
    runtime: &facets_runtime::FacetsRuntime,
    result: Result<SpaceMembershipMutationOutcome, facets_runtime::SpaceInviteMutationError>,
    client_mutation_id: String,
) -> SpaceMembershipMutationResultDto {
    match result {
        Ok(outcome) => {
            membership_outcome_result(outcome, Some(client_mutation_id), "spaces.invite-member")
        }
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.invite-member",
            crate::errors::space_invite_mutation_refusal(runtime, &error),
        ),
    }
}

pub fn ipc_cancel_space_invite(
    runtime: &FacetsRuntime,
    request: CancelSpaceInviteRequestDto,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id;
    let result = runtime
        .spaces_read_model()
        .cancel_space_invite(CancelSpaceInviteRequest {
            space_id: request.space_id,
            invite_id: request.invite_id,
        });
    match result {
        Ok(outcome) => {
            runtime.invites().withdraw_revoked_invites();
            membership_outcome_result(outcome, Some(client_mutation_id), "spaces.cancel-invite")
        }
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.cancel-invite",
            crate::errors::space_invite_mutation_refusal(runtime, &error),
        ),
    }
}

fn runtime_removal_request(request: RemoveSpaceMemberRequestDto) -> RemoveSpaceMemberRequest {
    RemoveSpaceMemberRequest {
        space_id: request.space_id,
        member_id: request.member_id,
        client_mutation_id: request.client_mutation_id,
    }
}

fn runtime_role_change_request(
    request: UpdateSpaceMemberRoleRequestDto,
) -> UpdateSpaceMemberRoleRequest {
    UpdateSpaceMemberRoleRequest {
        space_id: request.space_id,
        member_id: request.member_id,
        role: request.role.as_str().to_string(),
        client_mutation_id: request.client_mutation_id,
    }
}

fn recorded_membership_change_result(
    runtime: &FacetsRuntime,
    recorded: Result<
        Option<SpaceMembershipMutationOutcome>,
        facets_runtime::RuntimeStoreAccessError,
    >,
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> Option<SpaceMembershipMutationResultDto> {
    match recorded {
        Ok(None) => None,
        Ok(Some(outcome)) => Some(membership_outcome_result(
            outcome,
            client_mutation_id,
            mutation_kind,
        )),
        Err(error) => Some(refused_space_mutation_result(
            client_mutation_id,
            mutation_kind,
            crate::errors::space_authority_refusal(runtime, &error),
        )),
    }
}

pub fn existing_remove_space_member_result(
    runtime: &FacetsRuntime,
    request: &RemoveSpaceMemberRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> Option<SpaceMembershipMutationResultDto> {
    recorded_membership_change_result(
        runtime,
        runtime.spaces().existing_space_member_removal_outcome(
            &runtime_removal_request(request.clone()),
            expected_authority_fingerprint,
        ),
        Some(request.client_mutation_id.clone()),
        "spaces.remove-member",
    )
}

pub fn existing_update_space_member_role_result(
    runtime: &FacetsRuntime,
    request: &UpdateSpaceMemberRoleRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> Option<SpaceMembershipMutationResultDto> {
    recorded_membership_change_result(
        runtime,
        runtime.spaces().existing_space_member_role_change_outcome(
            &runtime_role_change_request(request.clone()),
            expected_authority_fingerprint,
        ),
        Some(request.client_mutation_id.clone()),
        "spaces.update-member-role",
    )
}

pub fn existing_retry_membership_action_result(
    runtime: &FacetsRuntime,
    request: &RetryMembershipActionRequestDto,
) -> Option<SpaceMembershipMutationResultDto> {
    recorded_membership_change_result(
        runtime,
        runtime.spaces().existing_membership_retry_outcome(
            facets_runtime::RetryMembershipActionRequest {
                space_id: request.space_id.clone(),
                action_id: request.action_id.clone(),
            },
        ),
        None,
        "spaces.retry-membership-action",
    )
}

pub fn ipc_remove_space_member(
    runtime: &FacetsRuntime,
    request: RemoveSpaceMemberRequestDto,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    let request = runtime_removal_request(request);
    match runtime.spaces().remove_space_member(request) {
        Ok(outcome) => {
            membership_outcome_result(outcome, Some(client_mutation_id), "spaces.remove-member")
        }
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.remove-member",
            crate::errors::space_authority_refusal(runtime, &error),
        ),
    }
}

pub fn ipc_remove_space_member_for_local_bridge(
    runtime: &FacetsRuntime,
    request: RemoveSpaceMemberRequestDto,
    expected_authority_fingerprint: &str,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    let request = runtime_removal_request(request);
    match runtime
        .spaces()
        .remove_space_member_for_local_bridge(request, expected_authority_fingerprint)
    {
        Ok(outcome) => {
            membership_outcome_result(outcome, Some(client_mutation_id), "spaces.remove-member")
        }
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.remove-member",
            crate::errors::space_authority_refusal(runtime, &error),
        ),
    }
}

pub fn ipc_update_space_member_role(
    runtime: &FacetsRuntime,
    request: UpdateSpaceMemberRoleRequestDto,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    let request = runtime_role_change_request(request);
    match runtime.spaces().update_space_member_role(request) {
        Ok(outcome) => membership_outcome_result(
            outcome,
            Some(client_mutation_id.clone()),
            "spaces.update-member-role",
        ),
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.update-member-role",
            crate::errors::space_authority_refusal(runtime, &error),
        ),
    }
}

pub fn ipc_update_space_member_role_for_local_bridge(
    runtime: &FacetsRuntime,
    request: UpdateSpaceMemberRoleRequestDto,
    expected_authority_fingerprint: &str,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    let request = runtime_role_change_request(request);
    match runtime
        .spaces()
        .update_space_member_role_for_local_bridge(request, expected_authority_fingerprint)
    {
        Ok(outcome) => membership_outcome_result(
            outcome,
            Some(client_mutation_id.clone()),
            "spaces.update-member-role",
        ),
        Err(error) => refused_space_mutation_result(
            Some(client_mutation_id),
            "spaces.update-member-role",
            crate::errors::space_authority_refusal(runtime, &error),
        ),
    }
}

pub fn sync_service_unavailable_membership_mutation_result(
    client_mutation_id: String,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    unavailable_space_mutation_result(
        Some(client_mutation_id),
        mutation_kind,
        crate::SpaceRefusalReasonDto::SyncServiceUnavailable,
    )
}

pub fn cli_grant_stale_membership_mutation_result(
    client_mutation_id: String,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    unavailable_space_mutation_result(
        Some(client_mutation_id),
        mutation_kind,
        crate::SpaceRefusalReasonDto::CliGrantStale,
    )
}

pub fn membership_retry_action_space_id(
    runtime: &FacetsRuntime,
    request: &RetryMembershipActionRequestDto,
) -> Result<facets_sync::SpaceId, &'static str> {
    runtime
        .spaces()
        .membership_retry_action_space_id(&request.space_id, &request.action_id)
        .map_err(|error| {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "local-bridge-dispatch",
                    facets_runtime::RuntimeDiagnosticStage::RECONCILE,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
            "membership-retry-unavailable"
        })
}

pub fn ipc_retry_membership_action(
    runtime: &FacetsRuntime,
    request: RetryMembershipActionRequestDto,
) -> SpaceMembershipMutationResultDto {
    let action_id = request.action_id.clone();
    match runtime.spaces().facets_runtime_retry_membership_action(
        facets_runtime::RetryMembershipActionRequest {
            space_id: request.space_id,
            action_id,
        },
    ) {
        Ok(outcome) => membership_outcome_result(outcome, None, "spaces.retry-membership-action"),
        Err(error) => refused_space_mutation_result(
            None,
            "spaces.retry-membership-action",
            crate::errors::space_authority_refusal(runtime, &error),
        ),
    }
}

pub(super) fn membership_outcome_result(
    outcome: SpaceMembershipMutationOutcome,
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> SpaceMembershipMutationResultDto {
    match outcome {
        SpaceMembershipMutationOutcome::Applied => {
            applied_space_mutation_result(client_mutation_id, mutation_kind)
        }
        SpaceMembershipMutationOutcome::Pending => {
            pending_space_mutation_result(client_mutation_id, mutation_kind)
        }
        SpaceMembershipMutationOutcome::Replayed => {
            replayed_space_mutation_result(client_mutation_id, mutation_kind)
        }
    }
}
