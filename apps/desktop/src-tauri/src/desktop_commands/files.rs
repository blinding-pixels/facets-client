use super::DesktopCommandHost;
use crate::diagnostics::{CommandDiagnostic, DiagnosticScopeKind};
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_query_project_files(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QueryProjectFilesRequestDto,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::QueryProjectFilesResponseDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        ProjectFiles,
        facets_host::facets_files_query_project_files(&DesktopCommandHost::new(&app), request),
        |response| (
            if response.unavailable_reason.is_none() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response.files.len() as u64
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_query_space_files(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QuerySpaceFilesRequestDto,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::QuerySpaceFilesResponseDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        SpaceFiles,
        facets_host::facets_files_query_space_files(&DesktopCommandHost::new(&app), request),
        |response| (
            if response.unavailable_reason.is_none() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response.files.len() as u64
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_query_tree(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QueryFileTreeRequestDto,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::QueryFileTreeResponseDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        FilesTree,
        facets_host::facets_files_query_tree(&DesktopCommandHost::new(&app), request),
        |response| (
            if response.unavailable_reason.is_none() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response.tree.as_ref().map_or(0, |tree| tree.nodes.len()) as u64
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_create_folder(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CreateFileFolderRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    facets_host::facets_files_create_folder(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_rename_node(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RenameFileNodeRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    facets_host::facets_files_rename_node(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_move_node(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::MoveFileNodeRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    facets_host::facets_files_move_node(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_move_node_to_trash(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::MoveFileNodeToTrashRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    facets_host::facets_files_move_node_to_trash(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_restore_node_from_trash(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RestoreFileNodeFromTrashRequestDto,
) -> facets_ipc::FileTreeMutationResponseDto {
    facets_host::facets_files_restore_node_from_trash(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_request_project_file_upload(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RequestProjectFileUploadRequestDto,
) -> facets_ipc::RequestProjectFileUploadResponseDto {
    facets_host::facets_files_request_project_file_upload(&DesktopCommandHost::new(&app), request)
        .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_request_space_file_upload(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RequestSpaceFileUploadRequestDto,
) -> facets_ipc::RequestSpaceFileUploadResponseDto {
    facets_host::facets_files_request_space_file_upload(&DesktopCommandHost::new(&app), request)
        .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_materialize(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesMaterializeRequestDto,
) -> facets_ipc::FilesMaterializeResponseDto {
    off_the_ordered_command_thread(
        &app,
        facets_runtime::TaskFailureSite::DesktopFileMaterializeTask,
        move |host| {
            let started = facets_clock_entropy::monotonic_now();
            let response = facets_host::facets_files_materialize(&host, request);
            let backend =
                facets_ipc::status_from_runtime(facets_ipc::MembershipMutationHost::runtime(&host));
            crate::diagnostics::record_command(
                host.app(),
                CommandDiagnostic {
                    command: "facets-files-materialize",
                    status: if response.file.is_some() {
                        "applied"
                    } else {
                        "unavailable"
                    },
                    unavailable_reason: response
                        .unavailable_reason
                        .map(facets_ipc::HostRefusalReason::as_str),
                    diagnostic_reason: response.diagnostic_reason.as_deref(),
                    backend_state: crate::diagnostics::backend_state_label(&backend.state),
                    local_store_state: crate::diagnostics::local_store_state_label(
                        &backend.local_store.state,
                    ),
                    scope_kind: Some(DiagnosticScopeKind::Space),
                    duration_ms: started.elapsed().as_millis(),
                },
            );
            response
        },
    )
    .await
}

async fn off_the_ordered_command_thread<T: Send + 'static>(
    app: &tauri::AppHandle<Wry>,
    site: facets_runtime::TaskFailureSite,
    command: impl FnOnce(DesktopCommandHost) -> T + Send + 'static,
) -> T {
    facets_host::CommandHost::run_blocking(
        &DesktopCommandHost::new(app),
        "files-operation",
        site,
        command,
    )
    .await
    .unwrap_or_else(|_recorded| std::process::abort())
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_preview_decision(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesPreviewDecisionRequestDto,
) -> facets_ipc::FilesPreviewDecisionResponseDto {
    facets_host::facets_files_preview_decision(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_open_externally(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesOpenExternallyRequestDto,
) -> facets_ipc::FilesOpenExternallyResponseDto {
    off_the_ordered_command_thread(
        &app,
        facets_runtime::TaskFailureSite::DesktopFileOpenExternalTask,
        move |host| facets_host::facets_files_open_externally(&host, request),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_export(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesExportRequestDto,
) -> facets_ipc::FilesExportResponseDto {
    off_the_ordered_command_thread(
        &app,
        facets_runtime::TaskFailureSite::DesktopFileExportTask,
        move |host| facets_host::facets_files_export(&host, request),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_associate_file_with_project(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::AssociateFileWithProjectRequestDto,
) -> facets_ipc::FilesActionResultDto {
    facets_host::facets_files_associate_file_with_project(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_remove_file_from_project(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RemoveFileFromProjectRequestDto,
) -> facets_ipc::FilesActionResultDto {
    facets_host::facets_files_remove_file_from_project(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_prepare_delete(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::PrepareDeleteRequestDto,
) -> facets_ipc::PrepareDeleteResponseDto {
    facets_host::facets_files_prepare_delete(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_delete_permanently(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesDeleteRequestDto,
) -> facets_ipc::FilesDeleteResponseDto {
    facets_host::facets_files_delete_permanently(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_create_share_link(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CreateFileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkUrlResponseDto {
    let mut created =
        facets_host::facets_files_create_share_link(&DesktopCommandHost::new(&app), request).await;
    created.url = None;
    created
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_files_share_links(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FileShareLinksRequestDto,
) -> facets_ipc::FileShareLinksResponseDto {
    facets_host::facets_files_share_links(&DesktopCommandHost::new(&app), request).await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_copy_share_link(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkUrlResponseDto {
    let mut copied =
        facets_host::facets_files_copy_share_link(&DesktopCommandHost::new(&app), request);
    if let Some(url) = copied.url.take() {
        if arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(url))
            .is_err()
        {
            copied.unavailable_reason =
                Some(facets_ipc::FileShareLinkUnavailableReasonDto::Unavailable);
        }
    }
    copied
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_revoke_share_link(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FileShareLinkRequestDto,
) -> facets_ipc::FileShareLinkRevokeResponseDto {
    facets_host::facets_files_revoke_share_link(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_files_withdraw_upload(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FilesWithdrawUploadRequestDto,
) -> facets_ipc::FilesActionResultDto {
    facets_host::facets_files_withdraw_upload(&DesktopCommandHost::new(&app), request)
}
