use facets_host::{PlatformUnlockKey, PlatformUnlockOperation, PlatformUnlockTransportFailure};
use facets_runtime::Zeroizing;
#[cfg(target_os = "macos")]
use std::{ffi::CString, os::raw::c_char};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativePlatformUnlockKey;

impl PlatformUnlockKey for NativePlatformUnlockKey {
    #[cfg(target_os = "macos")]
    fn perform(
        &self,
        operation: PlatformUnlockOperation,
        request_json: &str,
        cancel_epoch: u64,
    ) -> Result<Zeroizing<Vec<u8>>, PlatformUnlockTransportFailure> {
        let request_json =
            CString::new(request_json).or(Err(PlatformUnlockTransportFailure::RequestInvalid))?;
        let raw = match operation {
            PlatformUnlockOperation::Create => unsafe {
                facets_platform_unlock_key_create(request_json.as_ptr(), cancel_epoch)
            },
            PlatformUnlockOperation::Unwrap => unsafe {
                facets_platform_unlock_key_unwrap(request_json.as_ptr(), cancel_epoch)
            },
            PlatformUnlockOperation::SignChallenge => unsafe {
                facets_platform_unlock_key_sign_challenge(request_json.as_ptr(), cancel_epoch)
            },
            PlatformUnlockOperation::DiscardAll => unsafe {
                facets_platform_unlock_key_discard_all()
            },
        };
        unsafe {
            facets_host::take_platform_unlock_response(raw, |raw| {
                facets_platform_unlock_key_free_string(raw)
            })
        }
        .ok_or(PlatformUnlockTransportFailure::NoResponse)
    }

    #[cfg(not(target_os = "macos"))]
    fn perform(
        &self,
        _operation: PlatformUnlockOperation,
        _request_json: &str,
        _cancel_epoch: u64,
    ) -> Result<Zeroizing<Vec<u8>>, PlatformUnlockTransportFailure> {
        Err(PlatformUnlockTransportFailure::UnsupportedPlatform)
    }

    #[cfg(target_os = "macos")]
    fn cancel_before(&self, cancel_epoch: u64) {
        unsafe { facets_platform_unlock_key_cancel_before(cancel_epoch) };
    }

    #[cfg(not(target_os = "macos"))]
    fn cancel_before(&self, _cancel_epoch: u64) {}
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn facets_platform_unlock_key_create(
        request_json: *const c_char,
        cancel_epoch: u64,
    ) -> *mut c_char;
    fn facets_platform_unlock_key_unwrap(
        request_json: *const c_char,
        cancel_epoch: u64,
    ) -> *mut c_char;
    fn facets_platform_unlock_key_sign_challenge(
        request_json: *const c_char,
        cancel_epoch: u64,
    ) -> *mut c_char;
    fn facets_platform_unlock_key_cancel_before(cancel_epoch: u64);
    fn facets_platform_unlock_key_discard_all() -> *mut c_char;
    fn facets_platform_unlock_key_free_string(response_json: *mut c_char);
}
