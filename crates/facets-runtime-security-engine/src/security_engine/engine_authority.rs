use facets_crypto::VaultWrapProvider;
use std::sync::Arc;
use std::sync::Mutex;

pub struct SecurityEngine {
    pub(super) provider: Arc<dyn VaultWrapProvider>,
    pub(super) host: Arc<dyn super::SecurityEnginePolicyHost>,
    diagnostics: Mutex<
        Option<Arc<crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>>,
    >,
}

impl SecurityEngine {
    pub fn new(
        provider: impl VaultWrapProvider + 'static,
        host: Arc<dyn super::SecurityEnginePolicyHost>,
    ) -> Self {
        Self {
            provider: Arc::new(provider),
            host,
            diagnostics: Mutex::new(None),
        }
    }

    pub fn set_diagnostics_recorder(
        &self,
        recorder: Arc<crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
    ) {
        let mut diagnostics = self
            .diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *diagnostics = Some(recorder);
    }

    pub(crate) fn record_runtime_store_error(
        &self,
        event: crate::diagnostics::RuntimeStoreErrorDiagnostic,
    ) {
        if let Some(recorder) = self.diagnostics_recorder_handle() {
            recorder.record_runtime_store_error(event);
        }
    }

    pub fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        if let Some(recorder) = self.diagnostics_recorder_handle() {
            recorder.record_store_error_causes(stage, error);
        }
    }

    pub fn record_runtime_local_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                operation,
                stage,
                error_class,
                retryable,
            ),
        );
    }

    pub fn record_runtime_local_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        context: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        if let Some(recorder) = self.diagnostics_recorder_handle() {
            recorder.record_runtime_local_cause(stage, context, cause, retryable);
        }
    }

    pub fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) {
        if let Some(recorder) = self.diagnostics_recorder_handle() {
            recorder.record_runtime_operation_error(event);
        }
    }

    pub fn record_runtime_operation_transition(
        &self,
        event: crate::diagnostics::RuntimeOperationTransitionDiagnostic,
    ) {
        if let Some(recorder) = self.diagnostics_recorder_handle() {
            recorder.record_runtime_operation_transition(event);
        }
    }

    pub(crate) fn diagnostics_recorder_handle(
        &self,
    ) -> Option<Arc<crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>>
    {
        self.diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl std::fmt::Debug for SecurityEngine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SecurityEngine")
            .field("provider", &"vault-wrap-provider")
            .finish()
    }
}
