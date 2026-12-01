use super::mutations::upload_failure_status;
use super::{
    AssociateFileWithProjectRequestDto, CreateFileFolderRequestDto, FileActionReport,
    FileActionStatus, FilePreviewDecision, FilePreviewDisposition, FileTreeMutationResponseDto,
    FileTreeMutationSummary, FilesActionResultDto, FilesActionStatusDto, FilesDeleteRequestDto,
    FilesFileIdentityDto, FilesPreviewDecisionRequestDto, FilesPreviewDecisionResponseDto,
    FilesPreviewDispositionDto, FilesUnavailableReasonDto, MoveFileNodeRequestDto,
    MoveFileNodeToTrashRequestDto, QueryFileTreeResponseDto, RenameFileNodeRequestDto,
    RequestProjectFileUploadResponseDto, RestoreFileNodeFromTrashRequestDto,
};

pub(super) const PUBLIC_FILES_UNAVAILABLE_REASON: FilesUnavailableReasonDto =
    FilesUnavailableReasonDto::Unavailable;
const MAX_PUBLIC_IDENTIFIER_BYTES: usize = 256;
const MAX_PUBLIC_TREE_IDENTIFIER_BYTES: usize = 512;
const MAX_PUBLIC_TREE_LABEL_BYTES: usize = 512;
const SAFE_INVALID_FILE_ID: &str = "";

pub(super) fn preview_response(
    request: FilesPreviewDecisionRequestDto,
    decision: FilePreviewDecision,
) -> FilesPreviewDecisionResponseDto {
    FilesPreviewDecisionResponseDto {
        file_id: request.file_id,
        space_id: request.space_id,
        source_project_id: request.source_project_id,
        preview_disposition: match decision.preview_disposition {
            FilePreviewDisposition::InApp => FilesPreviewDispositionDto::InApp,
            FilePreviewDisposition::ExternalOnly => FilesPreviewDispositionDto::ExternalOnly,
            FilePreviewDisposition::Blocked => FilesPreviewDispositionDto::Blocked,
        },
        open_externally_allowed: decision.open_externally_allowed,
        export_allowed: decision.export_allowed,
        quarantine_required: decision.quarantine_required,
        unavailable_reason: decision.unavailable_reason.map(preview_unavailable_reason),
    }
}

pub(super) fn action_response(
    request: FilesFileIdentityDto,
    result: Result<FileActionReport, facets_runtime::FilesOpenFlowError>,
) -> FilesActionResultDto {
    match result {
        Ok(report) => FilesActionResultDto {
            file_id: public_response_file_id(request.file_id),
            space_id: public_response_identifier(request.space_id.into_string()).into(),
            source_project_id: public_response_optional_identifier_from_option(
                request.source_project_id,
            ),
            status: match report.status {
                FileActionStatus::Applied => FilesActionStatusDto::Applied,
                FileActionStatus::Unavailable => FilesActionStatusDto::Unavailable,
            },
            client_mutation_id: None,
            mutation_kind: None,
            generation: None,
            unavailable_reason: collapse_public_unavailable_reason(report.unavailable_reason),
        },
        Err(error) => FilesActionResultDto {
            file_id: public_response_file_id(request.file_id),
            space_id: public_response_identifier(request.space_id.into_string()).into(),
            source_project_id: public_response_optional_identifier_from_option(
                request.source_project_id,
            ),
            status: FilesActionStatusDto::Unavailable,
            client_mutation_id: None,
            mutation_kind: None,
            generation: None,
            unavailable_reason: collapse_public_unavailable_reason(Some(error.reason())),
        },
    }
}

pub(super) fn unavailable_upload_response(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
    reason: FilesUnavailableReasonDto,
) -> RequestProjectFileUploadResponseDto {
    RequestProjectFileUploadResponseDto {
        status: upload_failure_status(reason),
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        generation: None,
        file: None,
        unavailable_reason: Some(reason),
    }
}

pub(super) fn mutation_action_response(
    file_id: String,
    space_id: facets_sync::SpaceId,
    source_project_id: Option<String>,
    client_mutation_id: Option<String>,
    mutation_kind: &str,
    status: FilesActionStatusDto,
    unavailable_reason_value: Option<FilesUnavailableReasonDto>,
    generation: Option<u64>,
) -> FilesActionResultDto {
    FilesActionResultDto {
        file_id,
        space_id,
        source_project_id,
        status,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        generation: generation.map(|generation| crate::HostMutationGenerationDto { generation }),
        unavailable_reason: unavailable_reason_value,
    }
}

pub(super) fn file_tree_mutation_response(
    runtime: &facets_runtime::FacetsRuntime,
    context: facets_runtime::RuntimeDiagnosticErrorClass,
    result: Result<FileTreeMutationSummary, facets_runtime::FilesRuntimeError>,
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> FileTreeMutationResponseDto {
    match result {
        Ok(summary) => FileTreeMutationResponseDto {
            status: FilesActionStatusDto::Applied,
            client_mutation_id,
            mutation_kind: Some(mutation_kind.to_string()),
            generation: Some(crate::HostMutationGenerationDto {
                generation: summary.generation,
            }),
            tree: Some(summary.tree.into()),
            unavailable_reason: None,
        },
        Err(error) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    context.as_str(),
                    facets_runtime::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                    context,
                    false,
                );
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    context.as_str(),
                    facets_runtime::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                    error.diagnostic_class(),
                    false,
                );
            let reason = collapse_public_unavailable_reason(Some(error.reason()))
                .unwrap_or(PUBLIC_FILES_UNAVAILABLE_REASON);
            FileTreeMutationResponseDto {
                status: FilesActionStatusDto::Unavailable,
                client_mutation_id,
                mutation_kind: Some(mutation_kind.to_string()),
                generation: None,
                tree: None,
                unavailable_reason: Some(reason),
            }
        }
    }
}

pub(super) fn unavailable_file_tree_query_response() -> QueryFileTreeResponseDto {
    QueryFileTreeResponseDto {
        tree: None,
        unavailable_reason: Some(PUBLIC_FILES_UNAVAILABLE_REASON),
    }
}

pub(super) fn unavailable_file_tree_mutation_response(
    client_mutation_id: Option<String>,
    mutation_kind: &str,
) -> FileTreeMutationResponseDto {
    FileTreeMutationResponseDto {
        status: FilesActionStatusDto::Unavailable,
        client_mutation_id,
        mutation_kind: Some(mutation_kind.to_string()),
        generation: None,
        tree: None,
        unavailable_reason: Some(PUBLIC_FILES_UNAVAILABLE_REASON),
    }
}

pub(super) fn preview_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> FilesUnavailableReasonDto {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    match reason {
        Class::NOT_MATERIALIZED | Class::MATERIALIZED_ARTIFACT_MISSING => {
            FilesUnavailableReasonDto::MaterializationRequired
        }
        Class::LOCAL_UNLOCK_REQUIRED => FilesUnavailableReasonDto::Locked,
        _ => PUBLIC_FILES_UNAVAILABLE_REASON,
    }
}

pub(super) fn collapse_public_unavailable_reason(
    reason: Option<&'static str>,
) -> Option<FilesUnavailableReasonDto> {
    reason.map(|_| PUBLIC_FILES_UNAVAILABLE_REASON)
}

pub(super) fn public_response_file_id(file_id: String) -> String {
    public_response_identifier(file_id)
}

pub(super) fn public_response_identifier(identifier: String) -> String {
    if public_identifier_is_safe(&identifier) {
        identifier
    } else {
        SAFE_INVALID_FILE_ID.to_string()
    }
}

pub(super) fn public_response_optional_identifier(identifier: String) -> Option<String> {
    if public_identifier_is_safe(&identifier) {
        Some(identifier)
    } else {
        None
    }
}

pub(super) fn public_response_optional_client_mutation_id(identifier: String) -> Option<String> {
    if public_client_mutation_id_is_safe(&identifier) {
        Some(identifier)
    } else {
        None
    }
}

pub(super) fn public_response_optional_identifier_from_option(
    identifier: Option<String>,
) -> Option<String> {
    identifier.and_then(public_response_optional_identifier)
}

pub(super) fn public_identifier_is_safe(identifier: &str) -> bool {
    !identifier.trim().is_empty()
        && identifier.len() <= MAX_PUBLIC_IDENTIFIER_BYTES
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(super) fn public_client_mutation_id_is_safe(identifier: &str) -> bool {
    facets_crypto::ClientMutationId::parse(identifier).is_ok()
}

pub(super) fn public_tree_identifier_is_safe(identifier: &str) -> bool {
    !identifier.trim().is_empty()
        && identifier.len() <= MAX_PUBLIC_TREE_IDENTIFIER_BYTES
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':'))
}

pub(super) fn public_tree_label_is_safe(label: &str) -> bool {
    !label.trim().is_empty()
        && label.len() <= MAX_PUBLIC_TREE_LABEL_BYTES
        && !label.chars().any(char::is_control)
}

pub(super) fn file_identity_request_is_safe(request: &FilesFileIdentityDto) -> bool {
    public_identifier_is_safe(&request.file_id)
        && public_identifier_is_safe(&request.space_id)
        && request
            .source_project_id
            .as_deref()
            .is_none_or(public_identifier_is_safe)
}

pub(super) fn associate_request_is_safe(request: &AssociateFileWithProjectRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_identifier_is_safe(&request.file_id)
        && public_identifier_is_safe(&request.project_id)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn create_folder_request_is_safe(request: &CreateFileFolderRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_tree_identifier_is_safe(&request.parent_node_id)
        && public_tree_label_is_safe(&request.display_name)
        && public_tree_label_is_safe(&request.sibling_order_key)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn rename_node_request_is_safe(request: &RenameFileNodeRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_tree_identifier_is_safe(&request.node_id)
        && public_tree_label_is_safe(&request.display_name)
        && public_tree_label_is_safe(&request.sibling_order_key)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn move_node_request_is_safe(request: &MoveFileNodeRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_tree_identifier_is_safe(&request.node_id)
        && public_tree_identifier_is_safe(&request.new_parent_node_id)
        && public_tree_label_is_safe(&request.sibling_order_key)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn trash_node_request_is_safe(request: &MoveFileNodeToTrashRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_tree_identifier_is_safe(&request.node_id)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn restore_node_request_is_safe(request: &RestoreFileNodeFromTrashRequestDto) -> bool {
    public_identifier_is_safe(&request.space_id)
        && public_tree_identifier_is_safe(&request.node_id)
        && public_tree_identifier_is_safe(&request.restored_parent_node_id)
        && public_tree_label_is_safe(&request.sibling_order_key)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn delete_request_is_safe(request: &FilesDeleteRequestDto) -> bool {
    public_identifier_is_safe(&request.file_id)
        && public_identifier_is_safe(&request.space_id)
        && request
            .source_project_id
            .as_deref()
            .is_none_or(public_identifier_is_safe)
        && public_client_mutation_id_is_safe(&request.client_mutation_id)
}

pub(super) fn unavailable_preview_response(
    request: FilesPreviewDecisionRequestDto,
) -> FilesPreviewDecisionResponseDto {
    FilesPreviewDecisionResponseDto {
        file_id: public_response_file_id(request.file_id),
        space_id: public_response_identifier(request.space_id.into_string()).into(),
        source_project_id: public_response_optional_identifier_from_option(
            request.source_project_id,
        ),
        preview_disposition: FilesPreviewDispositionDto::Blocked,
        open_externally_allowed: false,
        export_allowed: false,
        quarantine_required: facets_runtime::quarantine_marking_supported(),
        unavailable_reason: Some(PUBLIC_FILES_UNAVAILABLE_REASON),
    }
}

pub(super) fn unavailable_file_identity_action_response(
    request: FilesFileIdentityDto,
) -> FilesActionResultDto {
    FilesActionResultDto {
        file_id: public_response_file_id(request.file_id),
        space_id: public_response_identifier(request.space_id.into_string()).into(),
        source_project_id: public_response_optional_identifier_from_option(
            request.source_project_id,
        ),
        status: FilesActionStatusDto::Unavailable,
        client_mutation_id: None,
        mutation_kind: None,
        generation: None,
        unavailable_reason: Some(PUBLIC_FILES_UNAVAILABLE_REASON),
    }
}

pub(super) fn surface_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> FilesUnavailableReasonDto {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    match reason {
        Class::LOCAL_UNLOCK_REQUIRED => FilesUnavailableReasonDto::Locked,
        Class::RESTORE_PENDING_REVALIDATION | Class::PROVIDER_UNAVAILABLE => {
            FilesUnavailableReasonDto::Deferred
        }
        Class::FILE_TOO_LARGE => FilesUnavailableReasonDto::TooLarge,
        Class::QUOTA_DENIED => FilesUnavailableReasonDto::QuotaDenied,
        Class::CLOUD_FILE_DURABILITY_UNAVAILABLE => FilesUnavailableReasonDto::CloudUnavailable,
        Class::ORIGINAL_UPLOADING => FilesUnavailableReasonDto::OriginalUploading,
        Class::SPACE_CLOSED => FilesUnavailableReasonDto::SpaceClosed,
        _ => FilesUnavailableReasonDto::Unavailable,
    }
}

pub(super) fn surface_upload_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> FilesUnavailableReasonDto {
    match reason {
        facets_runtime::RuntimeDiagnosticErrorClass::SPACE_PUBLISH_DENIED => {
            FilesUnavailableReasonDto::UploadDenied
        }
        _ => surface_unavailable_reason(reason),
    }
}

pub(super) fn surface_delete_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> FilesUnavailableReasonDto {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    match reason {
        Class::INVALID_FILE_AUTHORITY
        | Class::MEMBER_REVOKED
        | Class::DEVICE_REVOKED
        | Class::RELAY_SCOPE_DENIED => FilesUnavailableReasonDto::DeleteDenied,
        _ => surface_unavailable_reason(reason),
    }
}

#[cfg(test)]
mod unavailable_reason_tests {
    use super::{
        preview_unavailable_reason, surface_delete_unavailable_reason, surface_unavailable_reason,
        FilesUnavailableReasonDto,
    };
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;

    #[test]
    fn preview_reasons_expose_only_actionable_public_states() {
        for (reason, expected) in [
            (
                Class::NOT_MATERIALIZED,
                FilesUnavailableReasonDto::MaterializationRequired,
            ),
            (
                Class::MATERIALIZED_ARTIFACT_MISSING,
                FilesUnavailableReasonDto::MaterializationRequired,
            ),
            (
                Class::LOCAL_UNLOCK_REQUIRED,
                FilesUnavailableReasonDto::Locked,
            ),
            (
                Class::MEMBER_REVOKED,
                FilesUnavailableReasonDto::Unavailable,
            ),
            (
                Class::RESTORE_PENDING_REVALIDATION,
                FilesUnavailableReasonDto::Unavailable,
            ),
            (
                Class::FILE_PATH_ESCAPE,
                FilesUnavailableReasonDto::Unavailable,
            ),
            (
                Class::FILES_BROKER_SIGNER_MISSING,
                FilesUnavailableReasonDto::Unavailable,
            ),
        ] {
            assert_eq!(preview_unavailable_reason(reason), expected);
        }
    }

    #[test]
    fn authority_denials_surface_the_existing_delete_denied_contract() {
        for reason in [
            Class::INVALID_FILE_AUTHORITY,
            Class::MEMBER_REVOKED,
            Class::DEVICE_REVOKED,
            Class::RELAY_SCOPE_DENIED,
        ] {
            assert_eq!(
                surface_delete_unavailable_reason(reason),
                FilesUnavailableReasonDto::DeleteDenied
            );
        }
    }

    #[test]
    fn unrecognized_internal_reasons_collapse_without_crossing_the_files_boundary() {
        for reason in [
            Class::FILES_BROKER_SIGNER_MISSING,
            Class::FILE_PATH_ESCAPE,
            Class::STORE_ERROR,
        ] {
            assert_eq!(
                surface_unavailable_reason(reason),
                FilesUnavailableReasonDto::Unavailable
            );
        }
    }
}

#[cfg(test)]
mod tree_identifier_tests {
    use super::{public_tree_identifier_is_safe, MAX_PUBLIC_TREE_IDENTIFIER_BYTES};

    #[test]
    fn file_tree_identifiers_enforce_the_public_boundary() {
        assert!(public_tree_identifier_is_safe("folder:child_1-2"));
        assert!(public_tree_identifier_is_safe(
            &"n".repeat(MAX_PUBLIC_TREE_IDENTIFIER_BYTES)
        ));
        assert!(!public_tree_identifier_is_safe(""));
        assert!(!public_tree_identifier_is_safe(
            &"n".repeat(MAX_PUBLIC_TREE_IDENTIFIER_BYTES + 1)
        ));
        assert!(!public_tree_identifier_is_safe("folder/child"));
        assert!(!public_tree_identifier_is_safe("folder:\nchild"));
        assert!(!public_tree_identifier_is_safe("földer:child"));
    }
}
