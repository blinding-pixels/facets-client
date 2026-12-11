use facets_host::{PlatformUnlockKey, PlatformUnlockOperation, PlatformUnlockTransportFailure};
use facets_runtime::Zeroizing;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::ffi::CString;
#[cfg(target_os = "macos")]
use std::os::raw::c_char;

#[cfg(target_os = "windows")]
use crate::native::windows::platform_unlock_key::{
    facets_platform_unlock_key_cancel_before, facets_platform_unlock_key_create,
    facets_platform_unlock_key_discard_all, facets_platform_unlock_key_free_string,
    facets_platform_unlock_key_sign_challenge, facets_platform_unlock_key_unwrap,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativePlatformUnlockKey;

impl PlatformUnlockKey for NativePlatformUnlockKey {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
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

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn perform(
        &self,
        _operation: PlatformUnlockOperation,
        _request_json: &str,
        _cancel_epoch: u64,
    ) -> Result<Zeroizing<Vec<u8>>, PlatformUnlockTransportFailure> {
        Err(PlatformUnlockTransportFailure::UnsupportedPlatform)
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn cancel_before(&self, cancel_epoch: u64) {
        unsafe { facets_platform_unlock_key_cancel_before(cancel_epoch) };
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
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
