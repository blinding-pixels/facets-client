use super::read_queries::membership_role_from_runtime;
use super::result_mapping::*;
use super::{
    ApproveSpaceMemberReturnRequestDto, FacetsRuntime, OpaqueStoreErrorDto,
    OwnMemberReturnRequestDto, PendingMemberReturnRequestDto,
    QueryOwnMemberReturnRequestsRequestDto, QueryOwnMemberReturnRequestsResponseDto,
    QuerySpaceMemberReturnRequestsRequestDto, QuerySpaceMemberReturnRequestsResponseDto,
    SpaceMembershipMutationResultDto,
};

const APPROVE_MEMBER_RETURN_MUTATION_KIND: &str = "spaces.approve-member-return";

fn member_return_query_error(
    runtime: &facets_runtime::FacetsRuntime,
    reason: facets_runtime::InviteAdmissionRefusal,
) -> OpaqueStoreErrorDto {
    OpaqueStoreErrorDto {
        reason: crate::errors::invite_admission_space_authority_refusal(runtime, &reason).reason(),
        diagnostic: reason.diagnostic_class(),
    }
}

fn member_return_approval_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    refusal: &facets_runtime::MemberReturnApprovalRefusal,
) -> crate::errors::SpaceAuthorityRefusal {
    use crate::errors::SpaceAuthorityRefusal;
    use crate::SpaceRefusalReasonDto;
    match refusal {
        facets_runtime::MemberReturnApprovalRefusal::WordsMismatch => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberReturnWordsMismatch)
        }
        facets_runtime::MemberReturnApprovalRefusal::RequestUnavailable => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberReturnRequestUnavailable)
        }
        facets_runtime::MemberReturnApprovalRefusal::ClientMutationConflict => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::Unavailable)
        }
        facets_runtime::MemberReturnApprovalRefusal::CliGrantStale => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::CliGrantStale)
        }
        facets_runtime::MemberReturnApprovalRefusal::Admission(refusal) => {
            crate::errors::invite_admission_space_authority_refusal(runtime, refusal)
        }
    }
}

pub fn ipc_query_own_member_return_requests(
    runtime: &FacetsRuntime,
    _request: QueryOwnMemberReturnRequestsRequestDto,
) -> Result<QueryOwnMemberReturnRequestsResponseDto, OpaqueStoreErrorDto> {
    let requests = runtime
        .invites()
        .query_own_member_return_requests()
        .map_err(|error| member_return_query_error(runtime, error))?;
    Ok(QueryOwnMemberReturnRequestsResponseDto {
        requests: requests
            .into_iter()
            .map(|request| OwnMemberReturnRequestDto {
                state: if request.unavailable {
                    super::OwnMemberReturnRequestStateDto::Unavailable
                } else {
                    super::OwnMemberReturnRequestStateDto::AwaitingConfirmation
                },
                space_id: request.space_id,
                request_id: request.request_id,
                verification_words: request.verification_words,
            })
            .collect(),
    })
}

pub fn ipc_query_space_member_return_requests(
    runtime: &FacetsRuntime,
    request: QuerySpaceMemberReturnRequestsRequestDto,
) -> Result<QuerySpaceMemberReturnRequestsResponseDto, OpaqueStoreErrorDto> {
    let requests = runtime
        .invites()
        .query_space_member_return_requests(&request.space_id)
        .map_err(|error| member_return_query_error(runtime, error))?;
    Ok(QuerySpaceMemberReturnRequestsResponseDto {
        requests: requests
            .into_iter()
            .map(|request| {
                Ok(PendingMemberReturnRequestDto {
                    request_id: request.request_id,
                    member_id: request.member_id,
                    role: membership_role_from_runtime(request.role.as_str())?,
                })
            })
            .collect::<Result<Vec<_>, OpaqueStoreErrorDto>>()?,
    })
}

pub fn existing_approve_space_member_return_result(
    runtime: &FacetsRuntime,
    request: &ApproveSpaceMemberReturnRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> Option<SpaceMembershipMutationResultDto> {
    match runtime.invites().existing_member_return_approval_outcome(
        &runtime_member_return_approval(request.clone()),
        expected_authority_fingerprint,
    ) {
        Ok(None) => None,
        Ok(Some(outcome)) => Some(member_return_approval_result(
            runtime,
            Ok(outcome),
            request.client_mutation_id.clone(),
        )),
        Err(refusal) => Some(member_return_approval_result(
            runtime,
            Err(refusal),
            request.client_mutation_id.clone(),
        )),
    }
}

pub fn ipc_approve_space_member_return(
    runtime: &FacetsRuntime,
    request: ApproveSpaceMemberReturnRequestDto,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    member_return_approval_result(
        runtime,
        runtime
            .invites()
            .approve_member_return_under_unchanged_record(runtime_member_return_approval(request)),
        client_mutation_id,
    )
}

pub fn ipc_approve_space_member_return_for_local_bridge(
    runtime: &FacetsRuntime,
    request: ApproveSpaceMemberReturnRequestDto,
    expected_authority_fingerprint: &str,
) -> SpaceMembershipMutationResultDto {
    let client_mutation_id = request.client_mutation_id.clone();
    member_return_approval_result(
        runtime,
        runtime.invites().approve_member_return_for_local_bridge(
            runtime_member_return_approval(request),
            expected_authority_fingerprint,
        ),
        client_mutation_id,
    )
}

fn runtime_member_return_approval(
    request: ApproveSpaceMemberReturnRequestDto,
) -> facets_runtime::ApproveMemberReturnRequest {
    facets_runtime::ApproveMemberReturnRequest {
        space_id: request.space_id,
        request_id: request.request_id,
        verification_words: request.words,
        client_mutation_id: request.client_mutation_id,
    }
}

fn member_return_approval_result(
    runtime: &facets_runtime::FacetsRuntime,
    result: Result<
        facets_runtime::SpaceMembershipMutationOutcome,
        facets_runtime::MemberReturnApprovalRefusal,
    >,
    client_mutation_id: String,
) -> SpaceMembershipMutationResultDto {
    match result {
        Ok(outcome) => super::membership_commands::membership_outcome_result(
            outcome,
            Some(client_mutation_id),
            APPROVE_MEMBER_RETURN_MUTATION_KIND,
        ),
        Err(refusal) => refused_space_mutation_result(
            Some(client_mutation_id),
            APPROVE_MEMBER_RETURN_MUTATION_KIND,
            member_return_approval_refusal(runtime, &refusal),
        ),
    }
}
