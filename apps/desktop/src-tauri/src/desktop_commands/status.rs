use super::desktop_command_error::DesktopCommandError;
use super::DesktopCommandHost;
use tauri::{Manager, Wry};

#[tauri::command]
#[specta::specta]
pub(super) fn facets_backend_status(app: tauri::AppHandle<Wry>) -> facets_ipc::BackendStatusDto {
    facets_host::facets_backend_status(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_background_status(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::BackgroundStatusDto {
    facets_host::facets_background_status(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_diagnostics_status(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::DiagnosticsStatusDto {
    facets_host::diagnostics::facets_diagnostics_status(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_diagnostics_record_web_event(
    app: tauri::AppHandle<Wry>,
    event: facets_ipc::WebDiagnosticEventDto,
) {
    facets_host::diagnostics::record_web_event(
        crate::diagnostics::folder(&app).as_deref(),
        &app.state::<facets_runtime::FacetsRuntime>(),
        event,
    );
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_diagnostics_prepare_problem_report(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::ProblemReportRequestDto,
) -> Result<facets_ipc::ProblemReportBundleDto, facets_ipc::ProblemReportExportErrorDto> {
    facets_host::diagnostics::facets_diagnostics_prepare_problem_report(
        &DesktopCommandHost::new(&app),
        request,
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_sync_status(app: tauri::AppHandle<Wry>) -> facets_ipc::SyncStatusDto {
    facets_host::facets_sync_status(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_sync_activity(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::SyncActivityDto, DesktopCommandError> {
    let host = DesktopCommandHost::new(&app);
    tauri::async_runtime::spawn_blocking(move || facets_host::facets_sync_activity(&host))
        .await
        .map_err(|error| {
            let cause = DesktopCommandError::from_tauri_error(&error)
                .class(facets_runtime::TaskFailureSite::SyncActivityTask);
            app.state::<facets_runtime::FacetsRuntime>()
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "desktop-sync-activity",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    cause,
                    false,
                );
            DesktopCommandError(facets_runtime::TaskFailure::Failed)
        })
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_relay_status(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::RelayReadinessDto, String> {
    Ok(facets_host::facets_relay_status(&DesktopCommandHost::new(
        &app,
    )))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_app_runtime_snapshot_query(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::AppRuntimeSnapshotDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        AppRuntimeSnapshot,
        facets_host::facets_app_runtime_snapshot_query(&DesktopCommandHost::new(&app)),
        |response| (
            if response.degraded_surfaces.is_empty() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response
                .home
                .as_ref()
                .map_or(0, |home| home.notifications.len()
                    + home.quick_thoughts.len()) as u64
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_app_runtime_generation_query(app: tauri::AppHandle<Wry>) -> u64 {
    facets_host::facets_app_runtime_generation_query(&DesktopCommandHost::new(&app))
}
