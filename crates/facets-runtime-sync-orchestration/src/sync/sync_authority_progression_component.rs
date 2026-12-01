pub struct RuntimeSyncAuthorityProgression<'a, H: super::SyncAuthorityProgressionHost> {
    pub(super) cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
    pub(super) authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    pub(super) store: &'a crate::LocalStoreHandle,
    pub(super) diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    pub(super) host: &'a H,
}
impl<'a, H: super::SyncAuthorityProgressionHost> RuntimeSyncAuthorityProgression<'a, H> {
    pub fn new(
        cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            cloud_session_authority,
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

impl<H: super::SyncAuthorityProgressionHost>
    crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    for RuntimeSyncAuthorityProgression<'_, H>
{
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.host.sync_service_status()
    }
    fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        self.diagnostics.record_store_error_causes(stage, error);
    }
    fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) {
        self.diagnostics.record_runtime_operation_error(event)
    }
}
