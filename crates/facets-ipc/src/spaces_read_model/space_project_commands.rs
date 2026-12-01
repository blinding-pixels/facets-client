use super::result_mapping::space_project_mutation_status;
use super::{
    CreateProjectRequest, CreateProjectRequestDto, CreateProjectResponseDto, CreateSpaceRequest,
    CreateSpaceRequestDto, CreateSpaceResponseDto, FacetsRuntime, ForgetSpaceRequestDto,
    ForgetSpaceResponseDto, ReorderSpaceProjectsRequest, ReorderSpaceProjectsRequestDto,
    ReorderSpaceProjectsResponseDto, SpaceProjectMutationStatus,
};

pub fn create_space(
    runtime: &FacetsRuntime,
    request: CreateSpaceRequestDto,
) -> CreateSpaceResponseDto {
    let result = runtime.spaces().create_space(CreateSpaceRequest {
        name: request.name,
        client_mutation_id: request.client_mutation_id,
        color_tone: request
            .presentation
            .and_then(|presentation| presentation.color_tone)
            .map(|tone| tone.as_str().to_string()),
    });
    create_space_response_from_result(runtime, result)
}

pub fn create_space_for_local_bridge(
    runtime: &FacetsRuntime,
    request: CreateSpaceRequestDto,
    expected_authority_fingerprint: &str,
) -> CreateSpaceResponseDto {
    let result = runtime.spaces().create_space_for_local_bridge(
        CreateSpaceRequest {
            name: request.name,
            client_mutation_id: request.client_mutation_id,
            color_tone: request
                .presentation
                .and_then(|presentation| presentation.color_tone)
                .map(|tone| tone.as_str().to_string()),
        },
        expected_authority_fingerprint,
    );
    create_space_response_from_result(runtime, result)
}

fn create_space_response_from_result(
    runtime: &facets_runtime::FacetsRuntime,
    result: facets_runtime::CreateSpaceResult,
) -> CreateSpaceResponseDto {
    CreateSpaceResponseDto {
        status: space_project_mutation_status(result.status),
        space_id: result.space_id,
        unavailable_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Unavailable,
            result.refusal.as_ref(),
        ),
        denial_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Denied,
            result.refusal.as_ref(),
        ),
    }
}

pub fn create_project(
    runtime: &FacetsRuntime,
    request: CreateProjectRequestDto,
) -> CreateProjectResponseDto {
    let result = runtime.spaces().create_project(CreateProjectRequest {
        space_id: request.space_id,
        name: request.name,
        client_mutation_id: request.client_mutation_id,
        is_pinned: request
            .presentation
            .and_then(|presentation| presentation.is_pinned),
    });
    CreateProjectResponseDto {
        status: space_project_mutation_status(result.status),
        project_id: result.project_id,
        unavailable_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Unavailable,
            result.refusal.as_ref(),
        ),
        denial_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Denied,
            result.refusal.as_ref(),
        ),
    }
}

pub fn reorder_projects(
    runtime: &FacetsRuntime,
    request: ReorderSpaceProjectsRequestDto,
) -> ReorderSpaceProjectsResponseDto {
    let result = runtime
        .spaces()
        .reorder_projects(ReorderSpaceProjectsRequest {
            space_id: request.space_id,
            ordered_project_ids: request.ordered_project_ids,
        });
    ReorderSpaceProjectsResponseDto {
        status: space_project_mutation_status(result.status),
        unavailable_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Unavailable,
            result.refusal.as_ref(),
        ),
        denial_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Denied,
            result.refusal.as_ref(),
        ),
    }
}

pub fn open_space(
    runtime: &FacetsRuntime,
    request: super::OpenSpaceRequestDto,
) -> crate::BackendCommandDto {
    crate::command_from_report(
        "spaces-open-space",
        runtime,
        runtime.identity().note_space_opened(&request.space_id),
    )
}

pub fn forget_space(
    runtime: &FacetsRuntime,
    request: ForgetSpaceRequestDto,
) -> ForgetSpaceResponseDto {
    let result = runtime
        .spaces()
        .forget_space(facets_runtime::ForgetSpaceRequest {
            space_id: request.space_id,
            client_mutation_id: request.client_mutation_id,
        });
    ForgetSpaceResponseDto {
        status: space_project_mutation_status(result.status),
        unavailable_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Unavailable,
            result.refusal.as_ref(),
        ),
        denial_reason: refusal_reason(
            runtime,
            result.status,
            SpaceProjectMutationStatus::Denied,
            result.refusal.as_ref(),
        ),
    }
}

fn refusal_reason(
    runtime: &facets_runtime::FacetsRuntime,
    status: SpaceProjectMutationStatus,
    field_status: SpaceProjectMutationStatus,
    refusal: Option<&facets_runtime::SpaceProjectMutationRefusal>,
) -> Option<crate::SpaceRefusalReasonDto> {
    (status == field_status)
        .then_some(refusal)
        .flatten()
        .map(|refusal| crate::errors::space_project_mutation_refusal(runtime, refusal).reason())
}
