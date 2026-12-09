use super::desktop_command_error::DesktopCommandError;
use super::helpers::{
    finish_runtime_mutation_all_surfaces_with_host_sync_async, record_backend_command,
};
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_unlock(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
) -> Result<crate::diagnostics::MeasuredResponse<facets_ipc::BackendCommandDto>, DesktopCommandError>
{
    crate::diagnostics::measured_async_result!(
        &runtime,
        Unlock,
        {
            let started = facets_clock_entropy::monotonic_now();
            let response =
                facets_host::facets_vault_unlock(&super::DesktopCommandHost::new(&app)).await;
            record_backend_command(&app, "facets-vault-unlock", &response, started);
            Ok(response)
        },
        |response| {
            (
                if response.status == facets_ipc::BackendCommandStatusDto::Applied {
                    facets_runtime::MeasurementOutcome::Success
                } else {
                    facets_runtime::MeasurementOutcome::Refused
                },
                0,
            )
        }
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_recover_bootstrap(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    recorded(
        &app,
        "facets-vault-recover-bootstrap",
        facets_host::facets_vault_recover_bootstrap(&super::DesktopCommandHost::new(&app)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_set_aside(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    recorded(
        &app,
        "facets-vault-set-aside",
        facets_host::facets_vault_set_aside(&super::DesktopCommandHost::new(&app)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_start_over(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    recorded(
        &app,
        "facets-vault-start-over",
        facets_host::facets_vault_start_over(&super::DesktopCommandHost::new(&app)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_move_here(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    recorded(
        &app,
        "facets-vault-move-here",
        facets_host::facets_vault_move_here(&super::DesktopCommandHost::new(&app)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_lock(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    Ok(facets_host::facets_vault_lock(&super::DesktopCommandHost::new(&app)).await)
}

pub(crate) async fn lock_facets_and_refresh(
    app: &tauri::AppHandle<Wry>,
) -> facets_runtime::RuntimeCommandReport {
    let report = crate::hosts::lock_facets(app);
    finish_runtime_mutation_all_surfaces_with_host_sync_async(app).await;
    report
}

pub(crate) async fn close_runtime_data_and_refresh(
    app: &tauri::AppHandle<Wry>,
) -> facets_runtime::RuntimeCommandReport {
    let report = crate::hosts::close_runtime_data(app, crate::hosts::DesktopDataClose::Close).await;
    finish_runtime_mutation_all_surfaces_with_host_sync_async(app).await;
    report
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_window_pending_saves_flushed(
    flush: tauri::State<'_, crate::shell::WindowSaveFlush>,
    request_id: u64,
) {
    flush.confirm(request_id);
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_vault_link_this_device(
    app: tauri::AppHandle<Wry>,
    orchestrator: tauri::State<'_, crate::platform_unlock::DesktopUnlockOrchestrator>,
) -> Result<facets_ipc::AccountDeviceMutationResultDto, DesktopCommandError> {
    let started = facets_clock_entropy::monotonic_now();
    let host = super::DesktopCommandHost::new(&app);
    let response = orchestrator
        .core
        .link_this_device(&host, facets_host::CommandHost::device_link_screen(&host))
        .await;
    finish_runtime_mutation_all_surfaces_with_host_sync_async(&app).await;
    record_backend_command(&app, "facets-vault-link-this-device", &response, started);
    Ok(facets_ipc::AccountDeviceMutationResultDto::from_command(
        &response,
    ))
}

async fn recorded(
    app: &tauri::AppHandle<Wry>,
    command: &'static str,
    response: impl std::future::Future<Output = facets_ipc::BackendCommandDto>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    let started = facets_clock_entropy::monotonic_now();
    let response = response.await;
    record_backend_command(app, command, &response, started);
    Ok(response)
}
