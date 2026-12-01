use std::future::Future;

use facets_runtime::{
    FacetsRuntime, RuntimeUnixClockAccess, SyncRoundChanges, SyncServiceHostHooks,
};
use tauri::{AppHandle, Manager, Wry};

#[derive(Clone)]
pub(crate) struct DesktopSyncServiceHooks(pub(crate) AppHandle<Wry>);

impl SyncServiceHostHooks for DesktopSyncServiceHooks {
    fn runtime(&self) -> &FacetsRuntime {
        self.0.state::<FacetsRuntime>().inner()
    }

    fn spawn_sync_service_run(&self, run: impl Future<Output = ()> + Send + 'static) {
        tauri::async_runtime::spawn(run);
    }

    fn spawn_sync_service(&self, service: impl Future<Output = ()> + Send + 'static) {
        tauri::async_runtime::spawn(service);
    }

    async fn run_blocking<F, T>(
        &self,
        job: F,
    ) -> Result<T, facets_runtime::RuntimeDiagnosticErrorClass>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        crate::shell::run_host_refresh_on_blocking_thread(
            self.runtime().runtime_diagnostics_recorder(),
            job,
        )
        .await
        .map_err(crate::desktop_commands::DesktopCommandError::host_refresh_diagnostic_class)
    }

    fn log_sync_service_failure(&self, cause: facets_runtime::RuntimeDiagnosticErrorClass) {
        self.runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                "sync-service-host",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                cause,
                false,
            );
    }

    async fn wait_until_unix_ms(&self, deadline_unix_ms: u64) {
        let now_unix_ms = self.runtime().now_unix_ms().unwrap_or(deadline_unix_ms);
        tokio::time::sleep(std::time::Duration::from_millis(
            deadline_unix_ms.saturating_sub(now_unix_ms),
        ))
        .await;
    }

    async fn present_sync_round(&self, changes: SyncRoundChanges) -> Result<(), &'static str> {
        let refresh = facets_host::RuntimeRefresh::from_sync_round(&changes);
        let presented = crate::hosts::present_runtime_to_host_with_refresh_async(&self.0, refresh)
            .await
            .map(|_refresh| ());
        presented
    }

    fn record_runtime_live_sync_error(
        &self,
        stage: facets_runtime::RuntimeDiagnosticStage,
        error: &facets_runtime::RuntimeLiveSyncError,
    ) {
        crate::diagnostics::record_runtime_live_sync_error(&self.0, stage, error);
    }

    fn record_runtime_operation_transition(
        &self,
        event: facets_runtime::RuntimeOperationTransitionDiagnostic,
    ) {
        crate::diagnostics::record_runtime_operation_transition(&self.0, event);
    }
}
