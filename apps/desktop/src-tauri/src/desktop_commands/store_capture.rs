use super::DesktopCommandHost;
use crate::diagnostics::{CommandDiagnostic, DiagnosticScopeKind};
use facets_ipc::HostRefusalReason;
use tauri::{Manager, Wry};

#[tauri::command]
#[specta::specta]
pub(super) fn facets_preview_capture(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CapturePreviewRequestDto,
) -> facets_ipc::CapturePreviewResultDto {
    facets_host::facets_preview_capture(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_warm_capture_parser(app: tauri::AppHandle<Wry>) {
    let host = DesktopCommandHost::new(&app);
    facets_sync::run_blocking(move || facets_host::facets_warm_capture_parser(&host));
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_event_end_after_start_moves(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CaptureEventEndRequestDto,
) -> facets_ipc::CaptureEventEndDto {
    facets_host::facets_event_end_after_start_moves(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_submit_capture(
    app: tauri::AppHandle<Wry>,
    window: tauri::WebviewWindow,
    request: facets_ipc::CaptureSubmitRequestDto,
) -> facets_ipc::CaptureSubmitResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let scope_kind = capture_scope_kind(&request.scope);
    let response =
        facets_host::facets_submit_capture(&DesktopCommandHost::for_window(&app, &window), request);
    record_capture_command(
        &app,
        "facets-submit-capture",
        response.status.as_str(),
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        scope_kind,
        started,
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_capture_apply_via_shell(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CaptureSubmitRequestDto,
) -> facets_ipc::CaptureSubmitResponseDto {
    facets_host::facets_capture_apply_via_shell(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_resolve_capture(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CaptureResolveRequestDto,
) -> facets_ipc::CaptureResolveResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let scope_kind = capture_scope_kind(&request.scope);
    let response = facets_host::facets_resolve_capture(&DesktopCommandHost::new(&app), request);
    record_capture_command(
        &app,
        "facets-resolve-capture",
        response.status.as_str(),
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        scope_kind,
        started,
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_record_capture_space(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RecordCaptureSpaceRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    facets_host::facets_record_capture_space(&DesktopCommandHost::new(&app), request)
}

fn record_capture_command(
    app: &tauri::AppHandle<Wry>,
    command: &'static str,
    status: &str,
    unavailable_reason: Option<&str>,
    diagnostic_reason: Option<&str>,
    scope_kind: DiagnosticScopeKind,
    started: std::time::Instant,
) {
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
            scope_kind: Some(scope_kind),
            duration_ms: started.elapsed().as_millis(),
        },
    );
}

fn capture_scope_kind(scope: &facets_ipc::CaptureSurfaceScopeDto) -> DiagnosticScopeKind {
    match scope {
        facets_ipc::CaptureSurfaceScopeDto::Home { .. } => DiagnosticScopeKind::Home,
        facets_ipc::CaptureSurfaceScopeDto::Space { .. } => DiagnosticScopeKind::Space,
        facets_ipc::CaptureSurfaceScopeDto::Project { .. } => DiagnosticScopeKind::Project,
    }
}
