use super::DesktopCommandHost;
use crate::diagnostics::{CommandDiagnostic, DiagnosticScopeKind};
use tauri::{Manager, Wry};

#[tauri::command]
#[specta::specta]
pub(super) fn facets_space_operational_day_load(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::SpaceOperationalDayRequestDto,
) -> facets_ipc::SpaceOperationalDaysDto {
    facets_host::facets_space_operational_day_load(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_space_operational_surfaces_load(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QuerySpaceOperationalSurfacesRequestDto,
) -> crate::diagnostics::MeasuredResponse<facets_ipc::QuerySpaceOperationalSurfacesResponseDto> {
    crate::diagnostics::measured_read!(
        &runtime,
        SpaceOperationalData,
        facets_host::facets_space_operational_surfaces_load(
            &DesktopCommandHost::new(&app),
            request
        ),
        |response| (
            if response
                .surfaces
                .iter()
                .all(|surface| surface.unavailable_reason.is_none())
            {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Refused
            },
            response
                .surfaces
                .iter()
                .map(|surface| u64::from(surface.records.is_some()))
                .sum()
        )
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_space_operational_surface_apply_mutation(
    app: tauri::AppHandle<Wry>,
    window: tauri::WebviewWindow,
    request: facets_ipc::ApplySpaceOperationalMutationRequestDto,
) -> facets_ipc::SpaceOperationalSurfaceMutationResultDto {
    let started = facets_clock_entropy::monotonic_now();
    let fallback_space_id = request.space_id.clone();
    let host = DesktopCommandHost::for_window(&app, &window);
    let response = crate::shell::run_host_refresh_on_blocking_thread(
        app.state::<facets_runtime::FacetsRuntime>()
            .runtime_diagnostics_recorder(),
        move || facets_host::facets_space_operational_surface_apply_mutation(&host, request),
    )
    .await
    .unwrap_or_else(|_reason| {
        facets_ipc::space_operational_mutation_unavailable(fallback_space_id)
    });
    let runtime = app.state::<facets_runtime::FacetsRuntime>();
    record_space_operational_surface_diagnostic(
        &app,
        &runtime,
        "facets-space-operational-surface-apply-mutation",
        &response,
        started.elapsed(),
    );
    response
}

fn record_space_operational_surface_diagnostic(
    app: &tauri::AppHandle<Wry>,
    runtime: &facets_runtime::FacetsRuntime,
    command: &'static str,
    response: &facets_ipc::SpaceOperationalSurfaceMutationResultDto,
    duration: std::time::Duration,
) {
    let backend = facets_ipc::status_from_runtime(runtime);
    crate::diagnostics::record_command(
        app,
        CommandDiagnostic {
            command,
            status: response.status.as_str(),
            unavailable_reason: response
                .unavailable_reason
                .map(facets_ipc::HostRefusalReason::as_str),
            diagnostic_reason: None,
            backend_state: crate::diagnostics::backend_state_label(&backend.state),
            local_store_state: crate::diagnostics::local_store_state_label(
                &backend.local_store.state,
            ),
            scope_kind: Some(DiagnosticScopeKind::Space),
            duration_ms: duration.as_millis(),
        },
    );
}
