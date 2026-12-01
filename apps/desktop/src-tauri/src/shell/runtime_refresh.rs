use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, Runtime};

const APP_RUNTIME_UPDATED_EVENT: &str = "facets://app-runtime-updated";

pub(crate) async fn run_host_refresh_on_blocking_thread<F, T>(
    diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
    refresh: F,
) -> Result<T, crate::desktop_commands::DesktopCommandError>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(crate::diagnostics::store_worker(refresh))
        .await
        .map_err(|error| {
            let error = crate::desktop_commands::DesktopCommandError::from_tauri_error(&error);
            diagnostics.record_runtime_local_failure(
                "desktop-host-refresh",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                error.host_refresh_diagnostic_class(),
                false,
            );
            error
        })
}

pub(crate) fn emit_runtime_refresh<R: Runtime>(
    refresh: &facets_host::RuntimeRefresh,
    app: &AppHandle<R>,
) -> tauri::Result<()> {
    let runtime = app.try_state::<facets_runtime::FacetsRuntime>();
    refresh.emit_updated(runtime.as_deref(), |event| {
        app.emit(APP_RUNTIME_UPDATED_EVENT, event)
    })
}

#[derive(Debug, Default)]
pub(crate) struct DesktopRuntimeRefreshHost {
    inner: Mutex<DesktopRuntimeRefreshState>,
}

#[derive(Debug, Default)]
struct DesktopRuntimeRefreshState {
    pending: facets_host::RuntimeRefresh,
}

impl DesktopRuntimeRefreshHost {
    pub(crate) fn begin_cycle(&self) -> DesktopRuntimeRefreshCycle<'_> {
        DesktopRuntimeRefreshCycle { host: self }
    }

    fn record(&self, refresh: facets_host::RuntimeRefresh) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.pending.merge(refresh);
    }

    fn drain_pending(&self) -> facets_host::RuntimeRefresh {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut state.pending)
    }
}

pub(crate) struct DesktopRuntimeRefreshCycle<'a> {
    host: &'a DesktopRuntimeRefreshHost,
}

impl DesktopRuntimeRefreshCycle<'_> {
    pub(crate) fn record_refresh(&mut self, refresh: facets_host::RuntimeRefresh) {
        self.host.record(refresh);
    }

    pub(crate) fn drain<R: Runtime>(&mut self, app: &AppHandle<R>) -> facets_host::RuntimeRefresh {
        let refresh = self.host.drain_pending();
        let _ = emit_runtime_refresh(&refresh, app);
        refresh
    }

    #[cfg(test)]
    fn drain_without_emit(&mut self) -> facets_host::RuntimeRefresh {
        self.host.drain_pending()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_runtime_refresh_host_drains_recorded_surfaces_once() {
        let host = DesktopRuntimeRefreshHost::default();
        let mut cycle = host.begin_cycle();

        cycle.record_refresh(facets_host::RuntimeRefresh::from_surfaces([
            facets_ipc::AppRuntimeSurfaceDto::Spaces,
        ]));
        cycle.record_refresh(facets_host::RuntimeRefresh::from_surfaces([
            facets_ipc::AppRuntimeSurfaceDto::Home,
        ]));
        cycle.record_refresh(facets_host::RuntimeRefresh::from_surfaces([
            facets_ipc::AppRuntimeSurfaceDto::Spaces,
        ]));

        let drained = cycle.drain_without_emit();
        assert_eq!(
            drained.invalidated(),
            [
                facets_ipc::AppRuntimeSurfaceDto::Spaces,
                facets_ipc::AppRuntimeSurfaceDto::Home,
            ]
        );

        let mut next_cycle = host.begin_cycle();
        assert!(next_cycle.drain_without_emit().invalidated().is_empty());
    }

    #[test]
    fn undrained_runtime_refresh_remains_pending_for_the_next_cycle() {
        let host = DesktopRuntimeRefreshHost::default();
        {
            let mut cycle = host.begin_cycle();
            cycle.record_refresh(facets_host::RuntimeRefresh::from_surfaces([
                facets_ipc::AppRuntimeSurfaceDto::Spaces,
            ]));
        }

        let mut next_cycle = host.begin_cycle();
        assert_eq!(
            next_cycle.drain_without_emit().invalidated(),
            [facets_ipc::AppRuntimeSurfaceDto::Spaces]
        );
    }
}
