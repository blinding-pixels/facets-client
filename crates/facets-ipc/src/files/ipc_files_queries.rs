use super::mapping::*;
use super::{
    FacetsRuntime, QueryFileTreeRequest, QueryFileTreeRequestDto, QueryFileTreeResponseDto,
    QueryProjectFilesRequest, QueryProjectFilesRequestDto, QueryProjectFilesResponseDto,
    QuerySpaceFilesRequest, QuerySpaceFilesRequestDto, QuerySpaceFilesResponseDto,
};

pub fn query_project_files(
    runtime: &FacetsRuntime,
    request: QueryProjectFilesRequestDto,
) -> QueryProjectFilesResponseDto {
    match runtime
        .files()
        .query_project_files(QueryProjectFilesRequest {
            space_id: request.space_id,
            project_id: request.source_project_id,
        }) {
        Ok(files) => QueryProjectFilesResponseDto {
            files: files.into_iter().map(Into::into).collect(),
            unavailable_reason: None,
        },
        Err(error) => QueryProjectFilesResponseDto {
            files: Vec::new(),
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}

pub fn query_space_files(
    runtime: &FacetsRuntime,
    request: QuerySpaceFilesRequestDto,
) -> QuerySpaceFilesResponseDto {
    match runtime.files().query_space_files(QuerySpaceFilesRequest {
        space_id: request.space_id,
    }) {
        Ok(files) => QueryProjectFilesResponseDto {
            files: files.into_iter().map(Into::into).collect(),
            unavailable_reason: None,
        },
        Err(error) => QueryProjectFilesResponseDto {
            files: Vec::new(),
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}

pub fn query_file_tree(
    runtime: &FacetsRuntime,
    request: QueryFileTreeRequestDto,
) -> QueryFileTreeResponseDto {
    if !public_identifier_is_safe(&request.space_id) {
        return unavailable_file_tree_query_response();
    }
    match runtime.files().query_file_tree(QueryFileTreeRequest {
        space_id: request.space_id,
    }) {
        Ok(tree) => QueryFileTreeResponseDto {
            tree: Some(tree.into()),
            unavailable_reason: None,
        },
        Err(error) => QueryFileTreeResponseDto {
            tree: None,
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}
