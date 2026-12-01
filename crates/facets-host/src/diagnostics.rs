mod events;
mod files;

use crate::CommandHost;
pub use events::{
    backend_state_label, local_store_state_label, prepare, record_command,
    record_native_account_ceremony_transition, record_native_account_ceremony_transition_prepared,
    record_public_failure, record_runtime_live_sync_error, record_runtime_operation_error,
    record_runtime_operation_transition, record_web_event, runtime_operation_error_event,
    CommandDiagnostic, DiagnosticScopeKind, DiagnosticsSink,
};
#[cfg(feature = "perf-observers")]
pub use events::{record_native_startup, start_native_bootstrap};
#[cfg(feature = "perf-observers")]
pub use files::with_performance_capture_writer;
pub use files::{
    append_event_to_path, clear_diagnostic_files, prepare_problem_report_from_paths,
    DiagnosticsExportError,
};

pub fn facets_diagnostics_status(host: &impl CommandHost) -> facets_ipc::DiagnosticsStatusDto {
    prepare(host.diagnostics_folder().as_deref());
    events::status()
}

pub fn facets_diagnostics_prepare_problem_report(
    host: &impl CommandHost,
    request: facets_ipc::ProblemReportRequestDto,
) -> Result<facets_ipc::ProblemReportBundleDto, facets_ipc::ProblemReportExportErrorDto> {
    use facets_ipc::ProblemReportExportErrorDto;
    let active = host
        .diagnostics_folder()
        .as_deref()
        .map(files::active_sink_path)
        .ok_or(ProblemReportExportErrorDto::Unavailable)?;
    prepare_problem_report_from_paths(&[active.with_extension("ndjson.1"), active], request.title)
        .map_err(|error| {
            let (kind, class) = match error {
                DiagnosticsExportError::InvalidTitle => {
                    (ProblemReportExportErrorDto::InvalidTitle, None)
                }
                DiagnosticsExportError::ReadFailed(class) => {
                    (ProblemReportExportErrorDto::ReadFailed, Some(class))
                }
                DiagnosticsExportError::SerializeFailed(class) => {
                    (ProblemReportExportErrorDto::EncodeFailed, Some(class))
                }
            };
            if let Some(class) = class {
                host.runtime()
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "diagnostic-export",
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        class,
                        false,
                    );
            }
            kind
        })
}
