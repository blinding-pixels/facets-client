pub struct RuntimeOrderedLaneEngine<'a, H: super::OrderedLaneRuntimeHost> {
    pub(super) sync: &'a super::service_owner::SyncRuntime,
    pub(super) courier_dispatch: &'a super::courier_startup_registry::CourierStartupRegistry<H>,
    pub(super) authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    pub(super) store: &'a crate::LocalStoreHandle,
    pub(super) diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    pub(super) host: &'a H,
}
impl<'a, H: super::OrderedLaneRuntimeHost> RuntimeOrderedLaneEngine<'a, H> {
    pub fn new(
        sync: &'a super::service_owner::SyncRuntime,
        courier_dispatch: &'a super::courier_startup_registry::CourierStartupRegistry<H>,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
        host: &'a H,
    ) -> Self {
        Self {
            sync,
            courier_dispatch,
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

impl<H: super::OrderedLaneRuntimeHost>
    crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    for RuntimeOrderedLaneEngine<'_, H>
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
