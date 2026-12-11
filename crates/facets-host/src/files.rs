use crate::{present_and_sync, refresh_only, CommandHost, PickedFileKind};
use facets_ipc::AppRuntimeSurfaceDto;

pub fn observe_file_upload_state_changes(host: &impl CommandHost) {
    let observer = host.clone();
    host.runtime()
        .files()
        .observe_file_upload_state_changes(std::sync::Arc::new(move |change| {
            publish_file_upload_change(&observer, change);
        }));
}

pub fn publish_file_upload_change(
    host: &impl CommandHost,
    change: facets_runtime::FileUploadChange,
) {
    match change {
        facets_runtime::FileUploadChange::Progress => {
            refresh_only(host, [AppRuntimeSurfaceDto::Files])
        }
        facets_runtime::FileUploadChange::State => {
            refresh_only(host, [AppRuntimeSurfaceDto::Workspace])
        }
    }
}

pub(crate) fn finish_file_mutation(host: &impl CommandHost) {
    present_and_sync(host, []);
    refresh_only(host, [AppRuntimeSurfaceDto::Workspace]);
}

fn after_file_mutation<T>(host: &impl CommandHost, response: T) -> T {
    finish_file_mutation(host);
    response
}

pub fn facets_files_query_project_files(
    host: &impl CommandHost,
    request: facets_ipc::QueryProjectFilesRequestDto,
) -> facets_ipc::QueryProjectFilesResponseDto {
    facets_ipc::query_project_files(host.runtime(), request)
}

pub fn facets_files_query_space_files(
    host: &impl CommandHost,
    request: facets_ipc::QuerySpaceFilesRequestDto,
) -> facets_ipc::QuerySpaceFilesResponseDto {
    facets_ipc::query_space_files(host.runtime(), request)
}

pub fn facets_files_query_tree(
    host: &impl CommandHost,
    request: facets_ipc::QueryFileTreeRequestDto,
) -> facets_ipc::QueryFileTreeResponseDto {
    facets_ipc::query_file_tree(host.runtime(), request)
}

pub fn facets_files_create_folder(
    host: &impl CommandHost,
    request: facets_ipc::CreateFileFolderRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    after_file_mutation(
        host,
        facets_ipc::create_file_folder(host.runtime(), request),
    )
}

pub fn facets_files_rename_node(
    host: &impl CommandHost,
    request: facets_ipc::RenameFileNodeRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    after_file_mutation(host, facets_ipc::rename_file_node(host.runtime(), request))
}

pub fn facets_files_move_node(
    host: &impl CommandHost,
    request: facets_ipc::MoveFileNodeRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    after_file_mutation(host, facets_ipc::move_file_node(host.runtime(), request))
}

pub fn facets_files_move_node_to_trash(
    host: &impl CommandHost,
    request: facets_ipc::MoveFileNodeToTrashRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    after_file_mutation(
        host,
        facets_ipc::move_file_node_to_trash(host.runtime(), request),
    )
}

pub fn facets_files_restore_node_from_trash(
    host: &impl CommandHost,
    request: facets_ipc::RestoreFileNodeFromTrashRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    after_file_mutation(
        host,
        facets_ipc::restore_file_node_from_trash(host.runtime(), request),
    )
}

pub async fn facets_files_request_project_file_upload(
    host: &impl CommandHost,
    request: facets_ipc::RequestProjectFileUploadRequestDto,
) -> facets_ipc::RequestProjectFileUploadResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    request_file_upload(
        host,
        request,
        client_mutation_id,
        "files.project.upload",
        facets_ipc::request_project_file_upload_from_native_picked_path,
        facets_runtime::TaskFailureSite::DesktopFileProjectUploadTask,
    )
    .await
}

pub async fn facets_files_request_space_file_upload(
    host: &impl CommandHost,
    request: facets_ipc::RequestSpaceFileUploadRequestDto,
) -> facets_ipc::RequestSpaceFileUploadResponseDto {
    let client_mutation_id = request.client_mutation_id.clone();
    request_file_upload(
        host,
        request,
        client_mutation_id,
        "files.space.upload",
        facets_ipc::request_space_file_upload_from_native_picked_path,
        facets_runtime::TaskFailureSite::DesktopFileSpaceUploadTask,
    )
    .await
}

async fn request_file_upload<Request: Send + 'static>(
    host: &impl CommandHost,
    request: Request,
    client_mutation_id: String,
    mutation_kind: &'static str,
    ingest: fn(
        &facets_runtime::FacetsRuntime,
        Request,
        std::path::PathBuf,
    ) -> facets_ipc::RequestProjectFileUploadResponseDto,
    site: facets_runtime::TaskFailureSite,
) -> facets_ipc::RequestProjectFileUploadResponseDto {
    let runtime = host.runtime();
    let unavailable = facets_ipc::FilesUnavailableReasonDto::Unavailable;
    let Some(handoff) = runtime.host_handoff() else {
        return upload_response_without_file(client_mutation_id, mutation_kind, unavailable);
    };
    let Some(native_picked_path) = host.pick_file(&handoff, PickedFileKind::Any).await else {
        return upload_response_without_file(
            client_mutation_id,
            mutation_kind,
            facets_ipc::FilesUnavailableReasonDto::PickerDismissed,
        );
    };
    if !handoff.still_live() {
        return upload_response_without_file(client_mutation_id, mutation_kind, unavailable);
    }
    drop(handoff);
    host.run_blocking("files-operation", site, move |host| {
        after_file_mutation(&host, ingest(host.runtime(), request, native_picked_path))
    })
    .await
    .unwrap_or_else(|_recorded| {
        upload_response_without_file(client_mutation_id, mutation_kind, unavailable)
    })
}

fn upload_response_without_file(
    client_mutation_id: String,
    mutation_kind: &str,
    reason: facets_ipc::FilesUnavailableReasonDto,
) -> facets_ipc::RequestProjectFileUploadResponseDto {
    facets_ipc::RequestProjectFileUploadResponseDto {
        status: facets_ipc::FilesActionStatusDto::Unavailable,
        client_mutation_id: Some(client_mutation_id),
        mutation_kind: Some(mutation_kind.to_string()),
        generation: None,
        file: None,
        unavailable_reason: Some(reason),
    }
}

pub fn facets_files_materialize(
    host: &impl CommandHost,
    request: facets_ipc::FilesMaterializeRequestDto,
) -> facets_ipc::FilesMaterializeResponseDto {
    after_file_mutation(host, facets_ipc::materialize_file(host.runtime(), request))
}

pub fn facets_files_preview_decision(
    host: &impl CommandHost,
    request: facets_ipc::FilesPreviewDecisionRequestDto,
) -> facets_ipc::FilesPreviewDecisionResponseDto {
    facets_ipc::preview_decision(host.runtime(), request)
}

pub fn facets_files_open_externally(
    host: &impl CommandHost,
    request: facets_ipc::FilesOpenExternallyRequestDto,
) -> facets_ipc::FilesOpenExternallyResponseDto {
    after_file_mutation(host, facets_ipc::open_externally(host.runtime(), request))
}

pub fn facets_files_export(
    host: &impl CommandHost,
    request: facets_ipc::FilesExportRequestDto,
) -> facets_ipc::FilesExportResponseDto {
    after_file_mutation(host, facets_ipc::export_file(host.runtime(), request))
}

pub fn facets_files_associate_file_with_project(
    host: &impl CommandHost,
    request: facets_ipc::AssociateFileWithProjectRequestDto,
) -> facets_ipc::FilesActionResultDto {
    after_file_mutation(
        host,
        facets_ipc::associate_file_with_project(host.runtime(), request),
    )
}

pub fn facets_files_remove_file_from_project(
    host: &impl CommandHost,
    request: facets_ipc::RemoveFileFromProjectRequestDto,
) -> facets_ipc::FilesActionResultDto {
    after_file_mutation(
        host,
        facets_ipc::remove_file_from_project(host.runtime(), request),
    )
}

pub fn facets_files_prepare_delete(
    host: &impl CommandHost,
    request: facets_ipc::PrepareDeleteRequestDto,
) -> facets_ipc::PrepareDeleteResponseDto {
    facets_ipc::prepare_delete(host.runtime(), request)
}

pub fn facets_files_delete_permanently(
    host: &impl CommandHost,
    request: facets_ipc::FilesDeleteRequestDto,
) -> facets_ipc::FilesDeleteResponseDto {
    after_file_mutation(host, facets_ipc::delete_file(host.runtime(), request))
}

pub async fn facets_files_create_share_link(
    host: &impl CommandHost,
    request: facets_ipc::CreateFileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkUrlResponseDto {
    host.run_blocking(
        "file-share-link-create",
        facets_runtime::TaskFailureSite::FileShareLinkCreateTask,
        move |host| facets_ipc::create_file_share_link(host.runtime(), request),
    )
    .await
    .unwrap_or_else(|_recorded| facets_ipc::FileShareLinkUrlResponseDto {
        share_id: None,
        url: None,
        expires_at_epoch_seconds: None,
        unavailable_reason: Some(facets_ipc::FileShareLinkUnavailableReasonDto::Unavailable),
    })
}

pub async fn facets_files_share_links(
    host: &impl CommandHost,
    request: facets_ipc::FileShareLinksRequestDto,
) -> facets_ipc::FileShareLinksResponseDto {
    host.run_blocking(
        "file-share-link-list",
        facets_runtime::TaskFailureSite::FileShareLinkListTask,
        move |host| facets_ipc::file_share_links(host.runtime(), request),
    )
    .await
    .unwrap_or_else(|_recorded| facets_ipc::FileShareLinksResponseDto {
        links: None,
        unavailable_reason: Some(facets_ipc::FileShareLinkUnavailableReasonDto::Unavailable),
    })
}

pub fn facets_files_copy_share_link(
    host: &impl CommandHost,
    request: facets_ipc::FileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkUrlResponseDto {
    facets_ipc::copy_file_share_link(host.runtime(), request)
}

pub fn facets_files_revoke_share_link(
    host: &impl CommandHost,
    request: facets_ipc::FileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkRevokeResponseDto {
    facets_ipc::revoke_file_share_link(host.runtime(), request)
}

pub fn facets_files_withdraw_upload(
    host: &impl CommandHost,
    request: facets_ipc::FilesWithdrawUploadRequestDto,
) -> facets_ipc::FilesActionResultDto {
    after_file_mutation(host, facets_ipc::withdraw_upload(host.runtime(), request))
}
