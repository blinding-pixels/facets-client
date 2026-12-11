use super::DesktopCommandHost;
use crate::diagnostics::{CommandDiagnostic, DiagnosticScopeKind};
use tauri::Wry;

pub(super) struct ProjectDocumentFrame(facets_ipc::QueryProjectDocumentResponseDto);

impl specta::Type for ProjectDocumentFrame {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <facets_ipc::QueryProjectDocumentResponseDto as specta::Type>::definition(types)
    }
}

impl tauri::ipc::IpcResponse for ProjectDocumentFrame {
    fn body(self) -> tauri::Result<tauri::ipc::InvokeResponseBody> {
        Ok(tauri::ipc::InvokeResponseBody::Raw(
            facets_ipc::encode_project_document_frame(self.0)?,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_list_project_documents(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QueryProjectDocumentsRequestDto,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::QueryProjectDocumentsResponseDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        ProjectDocumentList,
        facets_host::facets_documents_list_project_documents(
            &DesktopCommandHost::new(&app),
            request
        ),
        |response| (
            if response.unavailable_reason.is_none() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response.documents.len() as u64
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_documents_import_markdown_from_native_file(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::ImportDocumentMarkdownResponseDto {
    facets_host::facets_documents_import_markdown_from_native_file(&DesktopCommandHost::new(&app))
        .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_documents_export_to_native_file(
    app: tauri::AppHandle<Wry>,
    window: tauri::WebviewWindow<Wry>,
    request: facets_ipc::ExportDocumentRequestDto,
) -> facets_ipc::ExportDocumentResponseDto {
    facets_host::facets_documents_export_to_native_file(
        &DesktopCommandHost::for_window(&app, &window),
        request,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_create_project_document(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryProjectDocumentsRequestDto,
) -> facets_ipc::CreateProjectDocumentResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let response = facets_host::facets_documents_create_project_document(
        &DesktopCommandHost::new(&app),
        request,
    );
    record_document_command_diagnostic(
        &app,
        "facets-documents-create-project-document",
        if response.document.is_some() {
            "applied"
        } else {
            "unavailable"
        },
        response
            .unavailable_reason
            .map(facets_ipc::HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        started.elapsed(),
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_get_project_document(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QueryProjectDocumentRequestDto,
) -> crate::diagnostics::MeasuredResponse<ProjectDocumentFrame> {
    crate::diagnostics::measured_read!(
        &runtime,
        LargeDocument,
        {
            let started = facets_clock_entropy::monotonic_now();
            let response = facets_host::facets_documents_get_project_document(
                &DesktopCommandHost::new(&app),
                request,
            );
            record_document_command_diagnostic(
                &app,
                "facets-documents-get-project-document",
                if response.document.is_some() {
                    "available"
                } else {
                    "unavailable"
                },
                response
                    .unavailable_reason
                    .map(facets_ipc::HostRefusalReason::as_str),
                response.diagnostic_reason.as_deref(),
                started.elapsed(),
            );
            ProjectDocumentFrame(response)
        },
        |ProjectDocumentFrame(response)| (
            if response.unavailable_reason.is_none() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response
                .document
                .as_ref()
                .map_or(0, |doc| u64::from(doc.state.is_some()))
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_save_document_update(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::SaveDocumentUpdateRequestDto,
) -> facets_ipc::DocumentMutationResultDto {
    let started = facets_clock_entropy::monotonic_now();
    let response =
        facets_host::facets_documents_save_document_update(&DesktopCommandHost::new(&app), request);
    record_document_mutation(
        &app,
        "facets-documents-save-document-update",
        &response,
        started,
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_delete_project_document(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteProjectDocumentRequestDto,
) -> facets_ipc::DocumentMutationResultDto {
    let started = facets_clock_entropy::monotonic_now();
    let response = facets_host::facets_documents_delete_project_document(
        &DesktopCommandHost::new(&app),
        request,
    );
    record_document_mutation(
        &app,
        "facets-documents-delete-project-document",
        &response,
        started,
    );
    response
}

fn record_document_mutation(
    app: &tauri::AppHandle<Wry>,
    command: &'static str,
    response: &facets_ipc::DocumentMutationResultDto,
    started: std::time::Instant,
) {
    record_document_command_diagnostic(
        app,
        command,
        response.status.as_str(),
        response
            .unavailable_reason
            .map(facets_ipc::HostRefusalReason::as_str),
        None,
        started.elapsed(),
    );
}

fn record_document_command_diagnostic(
    app: &tauri::AppHandle<Wry>,
    command: &'static str,
    status: &str,
    unavailable_reason: Option<&str>,
    diagnostic_reason: Option<&str>,
    duration: std::time::Duration,
) {
    use tauri::Manager;
    let backend = facets_ipc::status_from_runtime(&app.state::<facets_runtime::FacetsRuntime>());
    crate::diagnostics::record_command(
        app,
        CommandDiagnostic {
            command,
            status,
            unavailable_reason,
            diagnostic_reason,
            backend_state: crate::diagnostics::backend_state_label(&backend.state),
            local_store_state: crate::diagnostics::local_store_state_label(
                &backend.local_store.state,
            ),
            scope_kind: Some(DiagnosticScopeKind::Project),
            duration_ms: duration.as_millis(),
        },
    );
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_query_file_embeds(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryFileEmbedsRequestDto,
) -> facets_ipc::QueryFileEmbedsResponseDto {
    facets_host::facets_documents_query_file_embeds(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_documents_embed_file(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::EmbedFileRequestDto,
) -> facets_ipc::EmbedFileResponseDto {
    facets_host::facets_documents_embed_file(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_documents_embed_native_files(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::EmbedNativeFilesRequestDto,
) -> facets_ipc::EmbedNativeFilesResponseDto {
    let host = DesktopCommandHost::new(&app);
    facets_sync::run_blocking(move || {
        facets_host::facets_documents_embed_native_files(&host, request)
    })
    .await
    .unwrap_or_else(|_| facets_ipc::EmbedNativeFilesResponseDto {
        results: vec![facets_ipc::EmbedFileResponseDto {
            embed: None,
            unavailable_reason: Some(facets_ipc::FilesUnavailableReasonDto::Unavailable),
        }],
    })
}
