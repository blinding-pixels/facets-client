use super::mapping::*;
use super::{
    AssociateFileWithProjectRequest, AssociateFileWithProjectRequestDto, CreateFileFolderRequest,
    CreateFileFolderRequestDto, CreateProjectFileRequest, CreateProjectFileSource,
    CreateSpaceFileRequest, DeleteFilePermanentlyRequest, FacetsRuntime,
    FileTreeMutationResponseDto, FilesActionResultDto, FilesActionStatusDto,
    FilesDeleteConfirmationAssociatedProjectDto, FilesDeleteConfirmationDocumentDto,
    FilesDeleteConfirmationSummaryDto, FilesDeleteRequestDto, FilesDeleteResponseDto,
    FilesExportRequestDto, FilesExportResponseDto, FilesMaterializeRequestDto,
    FilesMaterializeResponseDto, FilesOpenExternallyRequestDto, FilesOpenExternallyResponseDto,
    FilesPreviewDecisionRequestDto, FilesPreviewDecisionResponseDto, FilesPreviewDispositionDto,
    FilesUnavailableReasonDto, FilesWithdrawUploadRequestDto, MoveFileNodeRequest,
    MoveFileNodeRequestDto, MoveFileNodeToTrashRequest, MoveFileNodeToTrashRequestDto,
    PrepareDeleteRequest, PrepareDeleteRequestDto, PrepareDeleteResponseDto,
    RemoveFileFromProjectRequestDto, RenameFileNodeRequest, RenameFileNodeRequestDto,
    RequestProjectFileUploadRequestDto, RequestProjectFileUploadResponseDto,
    RequestSpaceFileUploadRequestDto, RequestSpaceFileUploadResponseDto,
    RestoreFileNodeFromTrashRequest, RestoreFileNodeFromTrashRequestDto, WithdrawFileUploadRequest,
};

pub fn create_file_folder(
    runtime: &FacetsRuntime,
    request: CreateFileFolderRequestDto,
) -> FileTreeMutationResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !create_folder_request_is_safe(&request) {
        return unavailable_file_tree_mutation_response(
            public_response_optional_client_mutation_id(client_mutation_id),
            "files.tree.folder.create",
        );
    }
    file_tree_mutation_response(
        runtime,
        facets_runtime::RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_CREATE_FILE_FOLDER,
        runtime
            .files()
            .create_file_folder_mutation(CreateFileFolderRequest {
                space_id: request.space_id,
                parent_node_id: request.parent_node_id,
                display_name: request.display_name,
                sibling_order_key: request.sibling_order_key,
                client_mutation_id: request.client_mutation_id.clone(),
            }),
        Some(request.client_mutation_id),
        "files.tree.folder.create",
    )
}

pub fn rename_file_node(
    runtime: &FacetsRuntime,
    request: RenameFileNodeRequestDto,
) -> FileTreeMutationResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !rename_node_request_is_safe(&request) {
        return unavailable_file_tree_mutation_response(
            public_response_optional_client_mutation_id(client_mutation_id),
            "files.tree.node.rename",
        );
    }
    file_tree_mutation_response(
        runtime,
        facets_runtime::RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_RENAME_FILE_NODE,
        runtime
            .files()
            .rename_file_node_mutation(RenameFileNodeRequest {
                space_id: request.space_id,
                node_id: request.node_id,
                display_name: request.display_name,
                sibling_order_key: request.sibling_order_key,
                client_mutation_id: request.client_mutation_id.clone(),
            }),
        Some(request.client_mutation_id),
        "files.tree.node.rename",
    )
}

pub fn move_file_node(
    runtime: &FacetsRuntime,
    request: MoveFileNodeRequestDto,
) -> FileTreeMutationResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !move_node_request_is_safe(&request) {
        return unavailable_file_tree_mutation_response(
            public_response_optional_client_mutation_id(client_mutation_id),
            "files.tree.node.move",
        );
    }
    file_tree_mutation_response(
        runtime,
        facets_runtime::RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_MOVE_FILE_NODE,
        runtime
            .files()
            .move_file_node_mutation(MoveFileNodeRequest {
                space_id: request.space_id,
                node_id: request.node_id,
                new_parent_node_id: request.new_parent_node_id,
                sibling_order_key: request.sibling_order_key,
                client_mutation_id: request.client_mutation_id.clone(),
            }),
        Some(request.client_mutation_id),
        "files.tree.node.move",
    )
}

pub fn move_file_node_to_trash(
    runtime: &FacetsRuntime,
    request: MoveFileNodeToTrashRequestDto,
) -> FileTreeMutationResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !trash_node_request_is_safe(&request) {
        return unavailable_file_tree_mutation_response(
            public_response_optional_client_mutation_id(client_mutation_id),
            "files.tree.node.trash",
        );
    }
    file_tree_mutation_response(
        runtime,
        facets_runtime::RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_MOVE_FILE_NODE_TO_TRASH,
        runtime
            .files()
            .move_file_node_to_trash_mutation(MoveFileNodeToTrashRequest {
                space_id: request.space_id,
                node_id: request.node_id,
                client_mutation_id: request.client_mutation_id.clone(),
            }),
        Some(request.client_mutation_id),
        "files.tree.node.trash",
    )
}

pub fn restore_file_node_from_trash(
    runtime: &FacetsRuntime,
    request: RestoreFileNodeFromTrashRequestDto,
) -> FileTreeMutationResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !restore_node_request_is_safe(&request) {
        return unavailable_file_tree_mutation_response(
            public_response_optional_client_mutation_id(client_mutation_id),
            "files.tree.node.restore",
        );
    }
    file_tree_mutation_response(
        runtime,
        facets_runtime::RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_RESTORE_FILE_NODE_FROM_TRASH,
        runtime
            .files()
            .restore_file_node_from_trash_mutation(RestoreFileNodeFromTrashRequest {
                space_id: request.space_id,
                node_id: request.node_id,
                restored_parent_node_id: request.restored_parent_node_id,
                sibling_order_key: request.sibling_order_key,
                client_mutation_id: request.client_mutation_id.clone(),
            }),
        Some(request.client_mutation_id),
        "files.tree.node.restore",
    )
}

pub fn request_project_file_upload(
    runtime: &FacetsRuntime,
    request: RequestProjectFileUploadRequestDto,
) -> RequestProjectFileUploadResponseDto {
    let _ = runtime;
    unavailable_upload_response(
        public_response_optional_client_mutation_id(request.client_mutation_id),
        "files.project.upload",
        FilesUnavailableReasonDto::Unavailable,
    )
}

pub fn request_project_file_upload_from_local_bridge_path(
    runtime: &FacetsRuntime,
    request: RequestProjectFileUploadRequestDto,
    native_path: std::path::PathBuf,
    expected_authority_fingerprint: &str,
) -> RequestProjectFileUploadResponseDto {
    if runtime.authority().local_bridge_authority_fingerprint() != expected_authority_fingerprint {
        return unavailable_upload_response(
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.project.upload",
            FilesUnavailableReasonDto::Unavailable,
        );
    }
    request_project_file_upload_from_native_picked_path(runtime, request, native_path)
}

pub fn request_project_file_upload_from_native_picked_path(
    runtime: &FacetsRuntime,
    request: RequestProjectFileUploadRequestDto,
    native_picked_path: std::path::PathBuf,
) -> RequestProjectFileUploadResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !public_identifier_is_safe(&request.space_id)
        || !public_identifier_is_safe(&request.source_project_id)
        || !public_client_mutation_id_is_safe(&request.client_mutation_id)
    {
        return unavailable_upload_response(
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.project.upload",
            FilesUnavailableReasonDto::Unavailable,
        );
    }
    match runtime
        .files()
        .create_project_file(CreateProjectFileRequest {
            space_id: request.space_id,
            project_id: request.source_project_id,
            declared_media_type: None,
            source: CreateProjectFileSource::NativePickedPath(native_picked_path),
        }) {
        Ok(file) => RequestProjectFileUploadResponseDto {
            status: FilesActionStatusDto::Applied,
            client_mutation_id: public_response_optional_client_mutation_id(client_mutation_id),
            mutation_kind: Some("files.project.upload".to_string()),
            generation: None,
            file: Some(file.into()),
            unavailable_reason: None,
        },
        Err(error) => {
            let reason = surface_upload_unavailable_reason(error.public_class());
            RequestProjectFileUploadResponseDto {
                status: upload_failure_status(reason),
                client_mutation_id: public_response_optional_client_mutation_id(client_mutation_id),
                mutation_kind: Some("files.project.upload".to_string()),
                generation: None,
                file: None,
                unavailable_reason: Some(reason),
            }
        }
    }
}

pub fn request_space_file_upload_from_native_picked_path(
    runtime: &FacetsRuntime,
    request: RequestSpaceFileUploadRequestDto,
    native_picked_path: std::path::PathBuf,
) -> RequestSpaceFileUploadResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    if !public_identifier_is_safe(&request.space_id)
        || !public_client_mutation_id_is_safe(&request.client_mutation_id)
    {
        return unavailable_upload_response(
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.space.upload",
            FilesUnavailableReasonDto::Unavailable,
        );
    }
    match runtime.files().create_space_file(CreateSpaceFileRequest {
        space_id: request.space_id,
        declared_media_type: None,
        source: CreateProjectFileSource::NativePickedPath(native_picked_path),
    }) {
        Ok(file) => RequestProjectFileUploadResponseDto {
            status: FilesActionStatusDto::Applied,
            client_mutation_id: public_response_optional_client_mutation_id(client_mutation_id),
            mutation_kind: Some("files.space.upload".to_string()),
            generation: None,
            file: Some(file.into()),
            unavailable_reason: None,
        },
        Err(error) => {
            let reason = surface_upload_unavailable_reason(error.public_class());
            RequestProjectFileUploadResponseDto {
                status: upload_failure_status(reason),
                client_mutation_id: public_response_optional_client_mutation_id(client_mutation_id),
                mutation_kind: Some("files.space.upload".to_string()),
                generation: None,
                file: None,
                unavailable_reason: Some(reason),
            }
        }
    }
}

pub fn materialize_file(
    runtime: &FacetsRuntime,
    request: FilesMaterializeRequestDto,
) -> FilesMaterializeResponseDto {
    match runtime
        .files()
        .materialize_file_against_configured_relay_if_available(&request.file_id)
    {
        Ok(true) => {}
        Ok(false) => {}
        Err(error) => {
            return FilesMaterializeResponseDto {
                file: None,
                unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
                diagnostic_reason: Some(error.diagnostic_reason()),
            };
        }
    }
    match runtime.files().materialize_file(&request.file_id) {
        Ok(file) => FilesMaterializeResponseDto {
            file: Some(file.into()),
            unavailable_reason: None,
            diagnostic_reason: None,
        },
        Err(error) => FilesMaterializeResponseDto {
            file: None,
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
            diagnostic_reason: Some(error.diagnostic_reason()),
        },
    }
}

pub fn preview_decision(
    runtime: &FacetsRuntime,
    request: FilesPreviewDecisionRequestDto,
) -> FilesPreviewDecisionResponseDto {
    if !file_identity_request_is_safe(&request) {
        return unavailable_preview_response(request);
    }
    match runtime.files().file_preview_decision(&request.file_id) {
        Ok(decision) => preview_response(request, decision),
        Err(error) => FilesPreviewDecisionResponseDto {
            file_id: public_response_file_id(request.file_id),
            space_id: public_response_identifier(request.space_id.into_string()).into(),
            source_project_id: public_response_optional_identifier_from_option(
                request.source_project_id,
            ),
            preview_disposition: FilesPreviewDispositionDto::Blocked,
            open_externally_allowed: false,
            export_allowed: false,
            quarantine_required: facets_runtime::quarantine_marking_supported(),
            unavailable_reason: match error {
                facets_runtime::FilesPreviewPolicyError::LocalStoreNotOpen {
                    state: facets_runtime::LocalRuntimeState::Locked,
                } => Some(FilesUnavailableReasonDto::Locked),
                _ => Some(preview_unavailable_reason(error.public_class())),
            },
        },
    }
}

pub fn open_externally(
    runtime: &FacetsRuntime,
    request: FilesOpenExternallyRequestDto,
) -> FilesOpenExternallyResponseDto {
    if !file_identity_request_is_safe(&request) {
        return unavailable_file_identity_action_response(request);
    }
    let file_id = request.file_id.clone();
    action_response(
        request,
        runtime
            .files()
            .open_file_externally_with_user_consent(&file_id),
    )
}

pub fn export_file(
    runtime: &FacetsRuntime,
    request: FilesExportRequestDto,
) -> FilesExportResponseDto {
    if !file_identity_request_is_safe(&request) {
        return unavailable_file_identity_action_response(request);
    }
    let file_id = request.file_id.clone();
    action_response(request, runtime.files().export_file(&file_id))
}

pub fn associate_file_with_project(
    runtime: &FacetsRuntime,
    request: AssociateFileWithProjectRequestDto,
) -> FilesActionResultDto {
    file_project_association_response(request, "files.project.associate", |request| {
        runtime
            .files()
            .associate_file_with_project_mutation(request)
            .map(|summary| summary.generation)
    })
}

pub fn remove_file_from_project(
    runtime: &FacetsRuntime,
    request: RemoveFileFromProjectRequestDto,
) -> FilesActionResultDto {
    file_project_association_response(request, "files.project.remove", |request| {
        runtime
            .files()
            .remove_file_from_project_mutation(request)
            .map(|summary| summary.generation)
    })
}

fn file_project_association_response(
    request: AssociateFileWithProjectRequestDto,
    mutation_kind: &str,
    applied_generation: impl FnOnce(
        AssociateFileWithProjectRequest,
    ) -> Result<u64, facets_runtime::FilesRuntimeError>,
) -> FilesActionResultDto {
    let file_id = request.file_id.clone();
    if !associate_request_is_safe(&request) {
        return mutation_action_response(
            public_response_file_id(file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            None,
            public_response_optional_client_mutation_id(request.client_mutation_id),
            mutation_kind,
            FilesActionStatusDto::Unavailable,
            Some(PUBLIC_FILES_UNAVAILABLE_REASON),
            None,
        );
    }
    match applied_generation(AssociateFileWithProjectRequest {
        space_id: request.space_id.clone(),
        file_id: request.file_id.clone(),
        project_id: request.project_id,
        client_mutation_id: request.client_mutation_id.clone(),
    }) {
        Ok(generation) => mutation_action_response(
            file_id,
            request.space_id,
            None,
            Some(request.client_mutation_id),
            mutation_kind,
            FilesActionStatusDto::Applied,
            None,
            Some(generation),
        ),
        Err(error) => mutation_action_response(
            public_response_file_id(file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            None,
            public_response_optional_client_mutation_id(request.client_mutation_id),
            mutation_kind,
            FilesActionStatusDto::Unavailable,
            Some(surface_unavailable_reason(error.public_class())),
            None,
        ),
    }
}

pub fn prepare_delete(
    runtime: &FacetsRuntime,
    request: PrepareDeleteRequestDto,
) -> PrepareDeleteResponseDto {
    match runtime.files().prepare_delete(PrepareDeleteRequest {
        file_id: request.file_id.clone(),
        space_id: request.space_id.clone(),
        source_project_id: request.source_project_id.clone(),
    }) {
        Ok(summary) => PrepareDeleteResponseDto {
            summary: Some(FilesDeleteConfirmationSummaryDto {
                file_id: summary.file_id,
                space_id: summary.space_id,
                source_project_id: request.source_project_id,
                display_name: summary.display_name,
                other_associated_projects: summary
                    .other_associated_projects
                    .into_iter()
                    .map(|project| FilesDeleteConfirmationAssociatedProjectDto {
                        project_id: project.project_id,
                        name: project.name,
                    })
                    .collect(),
                used_in_documents: summary
                    .used_in_documents
                    .into_iter()
                    .map(FilesDeleteConfirmationDocumentDto::from)
                    .collect(),
                delete_allowed: summary.delete_allowed,
                unavailable_reason: (!summary.delete_allowed)
                    .then_some(FilesUnavailableReasonDto::DeleteDenied),
            }),
            unavailable_reason: None,
        },
        Err(error) => PrepareDeleteResponseDto {
            summary: None,
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}

pub fn delete_file(
    runtime: &FacetsRuntime,
    request: FilesDeleteRequestDto,
) -> FilesDeleteResponseDto {
    let file_id = request.file_id.clone();
    if !delete_request_is_safe(&request) {
        return mutation_action_response(
            public_response_file_id(request.file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            public_response_optional_identifier_from_option(request.source_project_id),
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.delete.permanent",
            FilesActionStatusDto::Unavailable,
            Some(PUBLIC_FILES_UNAVAILABLE_REASON),
            None,
        );
    }
    match runtime
        .files()
        .delete_file_permanently_mutation(DeleteFilePermanentlyRequest {
            file_id: file_id.clone(),
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        }) {
        Ok(summary) => mutation_action_response(
            request.file_id,
            request.space_id,
            request.source_project_id,
            Some(request.client_mutation_id),
            "files.delete.permanent",
            FilesActionStatusDto::Applied,
            None,
            Some(summary.generation),
        ),
        Err(error) => mutation_action_response(
            public_response_file_id(request.file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            public_response_optional_identifier_from_option(request.source_project_id),
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.delete.permanent",
            FilesActionStatusDto::Unavailable,
            Some(surface_delete_unavailable_reason(error.public_class())),
            None,
        ),
    }
}

pub fn withdraw_upload(
    runtime: &FacetsRuntime,
    request: FilesWithdrawUploadRequestDto,
) -> FilesActionResultDto {
    if !delete_request_is_safe(&request) {
        return mutation_action_response(
            public_response_file_id(request.file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            public_response_optional_identifier_from_option(request.source_project_id),
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.upload.withdraw",
            FilesActionStatusDto::Unavailable,
            Some(PUBLIC_FILES_UNAVAILABLE_REASON),
            None,
        );
    }
    match runtime
        .files()
        .withdraw_file_upload_mutation(WithdrawFileUploadRequest {
            file_id: request.file_id.clone(),
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        }) {
        Ok(summary) => mutation_action_response(
            request.file_id,
            request.space_id,
            request.source_project_id,
            Some(request.client_mutation_id),
            "files.upload.withdraw",
            FilesActionStatusDto::Applied,
            None,
            Some(summary.generation),
        ),
        Err(error) => mutation_action_response(
            public_response_file_id(request.file_id),
            public_response_identifier(request.space_id.into_string()).into(),
            public_response_optional_identifier_from_option(request.source_project_id),
            public_response_optional_client_mutation_id(request.client_mutation_id),
            "files.upload.withdraw",
            FilesActionStatusDto::Unavailable,
            Some(surface_unavailable_reason(error.public_class())),
            None,
        ),
    }
}

pub(super) fn upload_failure_status(reason: FilesUnavailableReasonDto) -> FilesActionStatusDto {
    match reason {
        FilesUnavailableReasonDto::QuotaDenied => FilesActionStatusDto::QuotaDenied,
        FilesUnavailableReasonDto::UploadDenied => FilesActionStatusDto::UploadDenied,
        FilesUnavailableReasonDto::CloudUnavailable => FilesActionStatusDto::CloudDenied,
        _ => FilesActionStatusDto::Unavailable,
    }
}
