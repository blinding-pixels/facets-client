#[cfg(target_os = "windows")]
pub(crate) mod background_notifications;

#[cfg(target_os = "windows")]
pub(crate) mod device_link_window;

#[cfg(target_os = "windows")]
pub(crate) mod platform_unlock_key;

#[cfg(target_os = "windows")]
pub(crate) mod recovery_phrase_window;

#[cfg(target_os = "windows")]
pub(crate) use recovery_phrase_window::{native_response_alloc, native_response_free};

#[cfg(target_os = "windows")]
pub(crate) const DEADLINE_TIMER: usize = 1;

#[cfg(target_os = "windows")]
pub(crate) fn read_edit_text(
    control: windows::Win32::Foundation::HWND,
) -> zeroize::Zeroizing<String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextLengthW, GetWindowTextW};
    let length = unsafe { GetWindowTextLengthW(control) };
    let capacity = usize::try_from(length.max(0)).unwrap_or(0) + 1;
    let mut buffer = zeroize::Zeroizing::new(vec![0u16; capacity]);
    let copied = unsafe { GetWindowTextW(control, buffer.as_mut_slice()) };
    zeroize::Zeroizing::new(String::from_utf16_lossy(
        &buffer[..usize::try_from(copied.max(0)).unwrap_or(0)],
    ))
}

#[cfg(target_os = "windows")]
pub(crate) fn record_window_outcome<T, O>(
    slot: &std::cell::RefCell<Option<T>>,
    outcome_field: impl FnOnce(&mut T) -> &mut Option<O>,
    outcome: O,
) {
    if let Some(state) = slot
        .try_borrow_mut()
        .as_deref_mut()
        .map_or(None, Option::as_mut)
    {
        let target = outcome_field(state);
        if target.is_none() {
            *target = Some(outcome);
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn build_background_notification_bridge(
    app: &crate::hosts::DesktopAppHandle,
) -> Option<Result<std::sync::Arc<dyn crate::hosts::BackgroundNotificationBridge>, &'static str>> {
    Some(Ok(std::sync::Arc::new(
        background_notifications::WindowsBackgroundNotificationBridge::new(app.clone()),
    )))
}

#[cfg(not(target_os = "windows"))]
#[allow(
    dead_code,
    reason = "macOS builds its own notification bridge in hosts/background_notifications.rs without calling this fallback"
)]
pub(crate) fn build_background_notification_bridge(
    _app: &crate::hosts::DesktopAppHandle,
) -> Option<Result<std::sync::Arc<dyn crate::hosts::BackgroundNotificationBridge>, &'static str>> {
    None
}
