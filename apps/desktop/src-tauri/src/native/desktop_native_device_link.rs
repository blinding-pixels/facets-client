use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static NATIVE_DEVICE_LINK_CANCEL_EPOCH: AtomicU64 = AtomicU64::new(0);

pub(crate) use facets_host::DeviceLinkCodeEntry as NativeDeviceLinkOutcome;

pub(crate) fn native_device_link_cancel_epoch() -> u64 {
    NATIVE_DEVICE_LINK_CANCEL_EPOCH.load(Ordering::SeqCst)
}

pub(crate) fn cancel_native_device_link_windows() {
    let cancel_before = NATIVE_DEVICE_LINK_CANCEL_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
    platform::cancel_before(cancel_before);
}

pub(crate) fn show_native_device_link_code(
    code_text: &str,
    expires_at_unix_ms: u64,
    cancel_epoch: u64,
    diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) -> NativeDeviceLinkOutcome {
    platform::run(
        Some(code_text),
        expires_at_unix_ms,
        cancel_epoch,
        &diagnostics,
    )
}

pub(crate) fn enter_native_device_link_code(
    expires_at_unix_ms: u64,
    cancel_epoch: u64,
    diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) -> NativeDeviceLinkOutcome {
    platform::run(None, expires_at_unix_ms, cancel_epoch, &diagnostics)
}

fn record_device_link_window_failure(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    class: facets_runtime::RuntimeDiagnosticErrorClass,
) -> NativeDeviceLinkOutcome {
    diagnostics.record_runtime_local_failure(
        "native-device-link",
        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
        class,
        false,
    );
    NativeDeviceLinkOutcome::Failed("native-device-link-window-unavailable")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceLinkHelperRequest<'a> {
    code_text: Option<&'a str>,
    expires_at_unix_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceLinkHelperResponse {
    status: String,
    code_text: Option<String>,
}

fn response_to_outcome(bytes: &[u8]) -> NativeDeviceLinkOutcome {
    match serde_json::from_slice::<DeviceLinkHelperResponse>(bytes) {
        Ok(DeviceLinkHelperResponse {
            status,
            code_text: Some(code_text),
        }) if status == "entered" => {
            NativeDeviceLinkOutcome::Entered(facets_runtime::Zeroizing::new(code_text))
        }
        Ok(response) if response.status == "expired" => {
            NativeDeviceLinkOutcome::Failed("device-link-expired")
        }
        Ok(response) if response.status == "cancelled" => NativeDeviceLinkOutcome::Closed,
        _ => NativeDeviceLinkOutcome::Failed("native-device-link-window-unavailable"),
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod platform {
    use std::ffi::{CStr, CString};
    #[cfg(target_os = "macos")]
    use std::os::raw::c_char;

    #[cfg(target_os = "windows")]
    use crate::native::windows::device_link_window::{
        facets_native_device_link_cancel_before, facets_native_device_link_enter,
        facets_native_device_link_show,
    };
    #[cfg(target_os = "windows")]
    use crate::native::windows::recovery_phrase_window::facets_native_recovery_phrase_free_string;

    use super::{
        record_device_link_window_failure, response_to_outcome, DeviceLinkHelperRequest,
        NativeDeviceLinkOutcome,
    };

    pub(super) fn run(
        code_text: Option<&str>,
        expires_at_unix_ms: u64,
        cancel_epoch: u64,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> NativeDeviceLinkOutcome {
        let bytes = match serde_json::to_vec(&DeviceLinkHelperRequest {
            code_text,
            expires_at_unix_ms,
        }) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = error;
                return record_device_link_window_failure(
                    diagnostics,
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_DEVICE_LINK_REQUEST_SERIALIZATION,
                );
            }
        };
        let request = match CString::new(bytes) {
            Ok(request) => request,
            Err(error) => {
                let _ = error;
                return record_device_link_window_failure(
                    diagnostics,
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_DEVICE_LINK_REQUEST_NUL,
                );
            }
        };
        let raw = unsafe {
            if code_text.is_some() {
                facets_native_device_link_show(request.as_ptr(), cancel_epoch)
            } else {
                facets_native_device_link_enter(request.as_ptr(), cancel_epoch)
            }
        };
        if raw.is_null() {
            return NativeDeviceLinkOutcome::Failed("native-device-link-window-unavailable");
        }
        let outcome = response_to_outcome(unsafe { CStr::from_ptr(raw) }.to_bytes());
        unsafe { facets_native_recovery_phrase_free_string(raw) };
        outcome
    }

    pub(super) fn cancel_before(cancel_epoch: u64) {
        unsafe { facets_native_device_link_cancel_before(cancel_epoch) };
    }

    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        fn facets_native_device_link_show(
            request_json: *const c_char,
            cancel_epoch: u64,
        ) -> *mut c_char;
        fn facets_native_device_link_enter(
            request_json: *const c_char,
            cancel_epoch: u64,
        ) -> *mut c_char;
        fn facets_native_device_link_cancel_before(cancel_epoch: u64);
        fn facets_native_recovery_phrase_free_string(response_json: *mut c_char);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::NativeDeviceLinkOutcome;

    pub(super) fn run(
        _code_text: Option<&str>,
        _expires_at_unix_ms: u64,
        _cancel_epoch: u64,
        _diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> NativeDeviceLinkOutcome {
        NativeDeviceLinkOutcome::Failed("native-device-link-window-unsupported")
    }

    pub(super) fn cancel_before(_cancel_epoch: u64) {}
}
