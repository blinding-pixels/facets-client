pub struct RuntimeCourierService<'a, H: super::CourierServiceRuntimeHost> {
    pub(super) sync: &'a super::service_owner::SyncRuntime,
    pub(super) authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    pub(super) store: &'a crate::LocalStoreHandle,
    pub(super) diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    pub(super) cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
    pub(super) live_sync_session:
        &'a std::sync::Arc<std::sync::Mutex<super::live::RuntimeLiveSyncSessionSlot>>,
    pub(super) host: &'a H,
}
impl<'a, H: super::CourierServiceRuntimeHost> RuntimeCourierService<'a, H> {
    pub fn new(
        sync: &'a super::service_owner::SyncRuntime,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
        live_sync_session: &'a std::sync::Arc<
            std::sync::Mutex<super::live::RuntimeLiveSyncSessionSlot>,
        >,
        host: &'a H,
    ) -> Self {
        Self {
            sync,
            authority,
            store,
            diagnostics,
            cloud_session_authority,
            live_sync_session,
            host,
        }
    }
}

impl<H: super::CourierServiceRuntimeHost>
    crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    for RuntimeCourierService<'_, H>
{
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.sync_service_status()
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
