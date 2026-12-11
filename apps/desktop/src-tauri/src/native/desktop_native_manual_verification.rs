use std::sync::atomic::{AtomicU64, Ordering};

use facets_host::NativeManualVerificationOutcome;
use facets_runtime::ManualVerificationNativeDisplay;

static NATIVE_MANUAL_VERIFICATION_CANCEL_EPOCH: AtomicU64 = AtomicU64::new(0);

pub(crate) fn native_manual_verification_cancel_epoch() -> u64 {
    NATIVE_MANUAL_VERIFICATION_CANCEL_EPOCH.load(Ordering::SeqCst)
}

pub(crate) fn cancel_native_manual_verification_windows() {
    let cancel_before = NATIVE_MANUAL_VERIFICATION_CANCEL_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
    platform::cancel_before(cancel_before);
}

pub(crate) fn run_native_manual_verification_flow(
    display: ManualVerificationNativeDisplay,
    cancel_epoch: u64,
    diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) -> NativeManualVerificationOutcome {
    platform::run(display, cancel_epoch, &diagnostics)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod platform {
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;
    use std::ptr::NonNull;

    #[cfg(target_os = "windows")]
    use crate::native::windows::recovery_phrase_window::{
        facets_native_manual_verification_cancel_before, facets_native_manual_verification_show,
        facets_native_recovery_phrase_free_string,
    };

    use facets_runtime::ManualVerificationNativeDisplay;
    use zeroize::Zeroize;

    use facets_host::{
        response_to_outcome, ManualVerificationHelperRequest, ManualVerificationHelperResponse,
        HELPER_FAILURE_REASON,
    };

    pub(super) fn run(
        display: ManualVerificationNativeDisplay,
        cancel_epoch: u64,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::NativeManualVerificationOutcome {
        let session_id = display.session_id.clone();
        let request = ManualVerificationHelperRequest::for_display(&display);
        run_helper_flow(session_id, &request, cancel_epoch, diagnostics)
    }

    pub(super) fn cancel_before(cancel_epoch: u64) {
        unsafe { facets_native_manual_verification_cancel_before(cancel_epoch) };
    }

    fn run_helper_flow(
        session_id: String,
        request: &ManualVerificationHelperRequest<'_>,
        cancel_epoch: u64,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::NativeManualVerificationOutcome {
        let request_bytes = match facets_zeroizing_buffer::FixedCapacityZeroizingBuffer::written_by(
            |writer| {
                serde_json::to_writer(writer, request).map_err(|error| {
                    diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_MANUAL_REQUEST_SERIALIZATION,
                        crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                        false,
                    );
                    std::io::Error::from(error)
                })
            },
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_MANUAL_REQUEST_SERIALIZATION,
                        facets_runtime::IoFailureSite::DesktopTauriIo.class(error.kind()),
                        false,
                    );
                return super::NativeManualVerificationOutcome::Failed(HELPER_FAILURE_REASON);
            }
        };
        let helper_output = run_helper_command(request_bytes.as_bytes(), cancel_epoch, diagnostics);
        drop(request_bytes);

        let mut helper_output = match helper_output {
            Ok(output) => output,
            Err(()) => {
                return super::NativeManualVerificationOutcome::Failed(HELPER_FAILURE_REASON)
            }
        };
        let outcome = parse_helper_output(session_id, &helper_output, diagnostics);
        helper_output.zeroize();
        outcome
    }

    struct ManualVerificationHelperOutput {
        stdout: Vec<u8>,
    }

    impl ManualVerificationHelperOutput {
        fn zeroize(&mut self) {
            self.stdout.zeroize();
        }
    }

    fn run_helper_command(
        request_bytes: &[u8],
        cancel_epoch: u64,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> Result<ManualVerificationHelperOutput, ()> {
        let request = CString::new(request_bytes).map_err(|error| {
            let _ = error;
            diagnostics.record_runtime_local_failure(
                "native-manual-verification",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_MANUAL_REQUEST_NUL,
                false,
            );
        })?;
        let response =
            NativeManualVerificationResponsePtr::show(&request, cancel_epoch, diagnostics);
        let mut request = request.into_bytes_with_nul();
        request.zeroize();
        let response = response?;
        let stdout = response.to_bytes();
        Ok(ManualVerificationHelperOutput { stdout })
    }

    struct NativeManualVerificationResponsePtr {
        raw: NonNull<c_char>,
    }

    impl NativeManualVerificationResponsePtr {
        fn show(
            request: &CString,
            cancel_epoch: u64,
            diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
        ) -> Result<Self, ()> {
            let raw =
                unsafe { facets_native_manual_verification_show(request.as_ptr(), cancel_epoch) };
            let raw = NonNull::new(raw).ok_or_else(|| {
                diagnostics.record_runtime_local_failure(
                    "native-manual-verification",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_MANUAL_WINDOW_UNAVAILABLE,
                    false,
                );
            })?;
            Ok(Self { raw })
        }

        fn to_bytes(&self) -> Vec<u8> {
            unsafe { CStr::from_ptr(self.raw.as_ptr()).to_bytes().to_vec() }
        }
    }

    impl Drop for NativeManualVerificationResponsePtr {
        fn drop(&mut self) {
            unsafe {
                let len = CStr::from_ptr(self.raw.as_ptr()).to_bytes().len();
                std::slice::from_raw_parts_mut(self.raw.as_ptr().cast::<u8>(), len + 1).zeroize();
                facets_native_recovery_phrase_free_string(self.raw.as_ptr());
            };
        }
    }

    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        fn facets_native_manual_verification_show(
            request_json: *const c_char,
            cancel_epoch: u64,
        ) -> *mut c_char;
        fn facets_native_manual_verification_cancel_before(cancel_epoch: u64);
        fn facets_native_recovery_phrase_free_string(response_json: *mut c_char);
    }

    fn parse_helper_output(
        session_id: String,
        output: &ManualVerificationHelperOutput,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::NativeManualVerificationOutcome {
        let response =
            match serde_json::from_slice::<ManualVerificationHelperResponse>(&output.stdout) {
                Ok(response) => response,
                Err(error) => {
                    diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_MANUAL_RESPONSE_JSON,
                        crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                        false,
                    );
                    return super::NativeManualVerificationOutcome::Failed(HELPER_FAILURE_REASON);
                }
            };
        response_to_outcome(session_id, response)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use facets_runtime::ManualVerificationNativeDisplay;

    pub(super) fn run(
        _display: ManualVerificationNativeDisplay,
        _cancel_epoch: u64,
        _diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::NativeManualVerificationOutcome {
        super::NativeManualVerificationOutcome::Failed(
            "native-manual-verification-window-unsupported",
        )
    }

    pub(super) fn cancel_before(_cancel_epoch: u64) {}
}
#[cfg(test)]
mod tests {
    use super::*;
    use facets_host::CANCELLED_REASON;

    fn display_for_peer() -> ManualVerificationNativeDisplay {
        ManualVerificationNativeDisplay {
            session_id: "manual-verification::account-a::account-b::7".to_string(),
            peer_account_id: "account-b".to_string(),
            peer_display_name: "Ava Member".to_string(),
            algorithm_id: "facets.manual-verification.bip39-english-word-list.v1".to_string(),
            words: vec!["actual-secret-word".to_string()],
            checksum_word: "actual-checksum-word".to_string(),
            expires_at_unix_ms: 42,
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_lock_cancels_every_manual_verification_window_requested_before_it() {
        let requested_before_lock = native_manual_verification_cancel_epoch();
        let flow = std::thread::spawn(move || {
            run_native_manual_verification_flow(
                display_for_peer(),
                requested_before_lock,
                std::sync::Arc::default(),
            )
        });
        cancel_native_manual_verification_windows();
        let deadline = facets_clock_entropy::monotonic_now() + std::time::Duration::from_secs(5);
        while !flow.is_finished() {
            assert!(
                facets_clock_entropy::monotonic_now() < deadline,
                "a window requested before the lock must not stay open after it"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(
            flow.join().expect("verification flow should finish"),
            NativeManualVerificationOutcome::Failed(CANCELLED_REASON)
        ));
    }
}
