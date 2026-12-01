const REMOVED_MEMBER_CATCHUP_DIAGNOSTIC_OPERATION: &str = "removed-member-catchup";

pub fn record_removed_member_catchup_transition(
    runtime: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    stage: crate::RuntimeDiagnosticStage,
    status: &'static str,
) {
    record_removed_member_catchup_transition_with_detail(runtime, stage, status, None);
}

pub fn record_removed_member_catchup_request_refusal(
    runtime: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    stage: crate::RuntimeDiagnosticStage,
    error_class: crate::RuntimeDiagnosticErrorClass,
) {
    record_removed_member_catchup_transition_with_detail(
        runtime,
        stage,
        "refused",
        Some(error_class.as_str()),
    );
}

fn record_removed_member_catchup_transition_with_detail(
    runtime: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    stage: crate::RuntimeDiagnosticStage,
    status: &'static str,
    detail: Option<&'static str>,
) {
    runtime.record_runtime_operation_transition(
        crate::diagnostics::RuntimeOperationTransitionDiagnostic {
            operation: REMOVED_MEMBER_CATCHUP_DIAGNOSTIC_OPERATION,
            stage,
            status,
            scope_kind: "sync-scope",
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            detail,
        },
    );
}
