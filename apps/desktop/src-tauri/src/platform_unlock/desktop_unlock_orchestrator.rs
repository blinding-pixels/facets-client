use super::FacetsRuntime;

#[derive(Clone, Default, Debug)]
pub struct DesktopUnlockOrchestrator {
    pub(crate) core: facets_host::UnlockOrchestrator,
}

pub(crate) struct DesktopDeviceLinkWindow {
    cancel_epoch: u64,
    diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
}

impl DesktopDeviceLinkWindow {
    pub(crate) fn new(runtime: &FacetsRuntime) -> Self {
        Self {
            cancel_epoch: crate::native::native_device_link_cancel_epoch(),
            diagnostics: runtime.runtime_diagnostics_recorder(),
        }
    }
}

impl facets_host::DeviceLinkScreen for DesktopDeviceLinkWindow {
    fn read_code(&self, expires_at_unix_ms: u64) -> facets_host::DeviceLinkCodeEntry {
        crate::native::enter_native_device_link_code(
            expires_at_unix_ms,
            self.cancel_epoch,
            std::sync::Arc::clone(&self.diagnostics),
        )
    }

    fn show_code(
        &self,
        code_text: &str,
        expires_at_unix_ms: u64,
    ) -> facets_host::DeviceLinkCodeEntry {
        crate::native::show_native_device_link_code(
            code_text,
            expires_at_unix_ms,
            self.cancel_epoch,
            std::sync::Arc::clone(&self.diagnostics),
        )
    }

    fn close_code(&self) {
        crate::native::cancel_native_device_link_windows();
    }
}
