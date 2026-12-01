#[path = "diagnostics/desktop_diagnostics_performance.rs"]
mod performance;
pub(crate) use performance::*;

use facets_host::diagnostics as host;
pub(crate) use host::{
    backend_state_label, local_store_state_label,
    record_native_account_ceremony_transition_prepared, CommandDiagnostic, DiagnosticScopeKind,
};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Wry};

pub(crate) fn folder(app: &AppHandle<Wry>) -> Option<PathBuf> {
    match app.path().app_local_data_dir() {
        Ok(app_data_dir) => Some(app_data_dir.join("diagnostics")),
        Err(error) => {
            crate::desktop_commands::DesktopCommandError::tauri_error_cause(&error)
                .write_diagnostic_to_stderr();
            None
        }
    }
}

pub(crate) fn prepare(app: &AppHandle<Wry>) {
    host::prepare(folder(app).as_deref());
}

pub(crate) fn record_command(app: &AppHandle<Wry>, event: CommandDiagnostic<'_>) {
    host::record_command(folder(app).as_deref(), event);
}

pub(crate) fn record_public_failure(
    app: &AppHandle<Wry>,
    failure: &facets_bridge::PublicFailure,
    command: Option<&str>,
) {
    host::record_public_failure(folder(app).as_deref(), failure, command);
}

pub(crate) fn record_native_account_ceremony_transition(
    app: &AppHandle<Wry>,
    stage: facets_runtime::RuntimeDiagnosticStage,
    status: &'static str,
) {
    host::record_native_account_ceremony_transition(folder(app).as_deref(), stage, status);
}

pub(crate) fn record_runtime_operation_error(
    app: &AppHandle<Wry>,
    event: facets_runtime::RuntimeOperationErrorDiagnostic,
) {
    host::record_runtime_operation_error(folder(app).as_deref(), event);
}

pub(crate) fn record_runtime_operation_transition(
    app: &AppHandle<Wry>,
    event: facets_runtime::RuntimeOperationTransitionDiagnostic,
) {
    host::record_runtime_operation_transition(folder(app).as_deref(), event);
}

pub(crate) fn record_runtime_live_sync_error(
    app: &AppHandle<Wry>,
    stage: facets_runtime::RuntimeDiagnosticStage,
    error: &facets_runtime::RuntimeLiveSyncError,
) {
    host::record_runtime_live_sync_error(folder(app).as_deref(), stage, error);
}

#[cfg(feature = "perf-observers")]
pub(crate) fn record_native_startup(app: &AppHandle<Wry>) {
    host::record_native_startup(folder(app).as_deref());
}
