pub(crate) use facets_runtime_foundation::diagnostics::*;

#[path = "diagnostics/runtime_diagnostics_performance.rs"]
pub(crate) mod performance;

#[cfg(feature = "perf-observers")]
pub use facets_store::{
    current_store_call_capture, measure_store_calls, StoreCallCapture, StoreCallTiming,
};

impl crate::FacetsRuntime {
    pub fn runtime_diagnostics_recorder(
        &self,
    ) -> std::sync::Arc<crate::RuntimeDiagnosticsRecorder> {
        std::sync::Arc::clone(&self.diagnostics)
    }

    pub fn set_runtime_diagnostics_sink(&self, sink: RuntimeDiagnosticsHandle) {
        self.diagnostics.store_runtime_diagnostics_sink(sink);
        self.security
            .set_diagnostics_recorder(std::sync::Arc::clone(&self.diagnostics));
    }

    pub fn record_search_failure(&self, error: &crate::RuntimeStoreAccessError) {
        self.diagnostics.record_runtime_local_failure(
            "search",
            crate::RuntimeDiagnosticStage::LOCAL_STORE,
            {
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    error,
                );
                error.diagnostic_class()
            },
            error.diagnostic_retryable(),
        );
    }

    pub fn record_file_cleanup_failure(
        &self,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "file-cleanup",
            crate::RuntimeDiagnosticStage::FILE_CLEANUP_DRAIN,
            error_class,
            retryable,
        );
    }

    pub fn record_sync_link_failure(
        &self,
        stage: RuntimeDiagnosticStage,
        error_class: RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics
            .record_runtime_local_failure("sync-link", stage, error_class, false);
    }

    pub fn record_file_upload_failure(
        &self,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "file-upload",
            crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,
            error_class,
            retryable,
        );
    }

    pub fn record_app_runtime_surface_failure(
        &self,
        stage: RuntimeDiagnosticStage,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        debug_assert!(RUNTIME_DIAGNOSTIC_OPERATIONS.contains(&APP_RUNTIME_SURFACE_READ_OPERATION));
        self.diagnostics.record_runtime_local_failure(
            APP_RUNTIME_SURFACE_READ_OPERATION,
            stage,
            error_class,
            retryable,
        );
    }
}

pub fn runtime_store_error_diagnostic_class(
    error: &facets_store::StoreError,
) -> RuntimeDiagnosticErrorClass {
    crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error)
}
