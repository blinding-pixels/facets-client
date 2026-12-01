use crate::diagnostics::CommandDiagnostic;
use tauri::{Manager, Wry};

pub(super) async fn finish_runtime_mutation_all_surfaces_with_host_sync_async(
    app: &tauri::AppHandle<Wry>,
) {
    sync_runtime_to_host_recording_refresh_failure(
        app,
        facets_host::RuntimeRefresh::from_surfaces(facets_host::ALL_RUNTIME_SURFACES),
        facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MUTATION_ALL_SURFACES_REFRESH,
        facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MUTATION_ALL_SURFACES_REFRESH_UNEXPECTED_REASON,
    )
    .await;
}

pub(super) async fn sync_runtime_to_host_recording_refresh_failure(
    app: &tauri::AppHandle<Wry>,
    refresh: facets_host::RuntimeRefresh,
    refresh_unavailable: facets_runtime::RuntimeDiagnosticErrorClass,
    unexpected_reason: facets_runtime::RuntimeDiagnosticErrorClass,
) {
    if let Err(reason) = crate::hosts::sync_runtime_to_host_with_refresh_async(app, refresh).await {
        app.state::<facets_runtime::FacetsRuntime>()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                refresh_unavailable.as_str(),
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                match reason {
                    "desktop-runtime-refresh-unavailable" => refresh_unavailable,
                    _ => unexpected_reason,
                },
                false,
            );
    }
}

pub(super) fn record_backend_command(
    app: &tauri::AppHandle<Wry>,
    command: &'static str,
    response: &facets_ipc::BackendCommandDto,
    started: std::time::Instant,
) {
    crate::diagnostics::record_command(
        app,
        CommandDiagnostic {
            command,
            status: match response.status {
                facets_ipc::BackendCommandStatusDto::Applied => "applied",
                facets_ipc::BackendCommandStatusDto::Unavailable => "unavailable",
            },
            unavailable_reason: response.unavailable_reason.as_deref(),
            diagnostic_reason: response.unavailable_reason.as_deref(),
            backend_state: crate::diagnostics::backend_state_label(&response.backend.state),
            local_store_state: crate::diagnostics::local_store_state_label(
                &response.backend.local_store.state,
            ),
            scope_kind: None,
            duration_ms: started.elapsed().as_millis(),
        },
    );
}
