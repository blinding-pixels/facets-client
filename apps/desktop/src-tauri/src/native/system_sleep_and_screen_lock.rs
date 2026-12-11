#[cfg(target_os = "macos")]
pub(crate) fn observe_system_sleep_and_screen_lock(app: &tauri::AppHandle<tauri::Wry>) {
    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
    use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSString};
    use std::ptr::NonNull;

    let reconcile_on_wake = {
        let app = app.clone();
        RcBlock::new(move |_notification: NonNull<NSNotification>| {
            reconcile_after_wake(&app);
        })
    };
    let lock_on_screen_lock = {
        let app = app.clone();
        RcBlock::new(move |_notification: NonNull<NSNotification>| {
            lock_after_screen_lock(&app);
        })
    };
    let screen_is_locked = NSString::from_str("com.apple.screenIsLocked");
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidWakeNotification),
                None,
                None,
                &reconcile_on_wake,
            );
        NSDistributedNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(&screen_is_locked),
                None,
                None,
                &lock_on_screen_lock,
            );
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn reconcile_after_wake(app: &tauri::AppHandle<tauri::Wry>) {
    use tauri::Manager;
    app.state::<facets_runtime::FacetsRuntime>()
        .background()
        .request_background_reminder_reconciliation();
    app.state::<crate::hosts::BackgroundNotificationHost>()
        .sync_runtime_actions(app);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn lock_after_screen_lock(app: &tauri::AppHandle<tauri::Wry>) {
    let app = app.clone();
    facets_sync::launch(async move {
        crate::desktop_commands::lock_facets_and_refresh(&app).await;
    });
}

#[cfg(target_os = "windows")]
pub(crate) fn observe_system_sleep_and_screen_lock(app: &tauri::AppHandle<tauri::Wry>) {
    let app = app.clone();
    drop(facets_sync::run_blocking(move || {
        session_events::observe(app)
    }));
}

#[cfg(target_os = "windows")]
mod session_events {
    use std::sync::{mpsc, OnceLock};
    use std::time::Duration;

    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        RegisterClassW, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, WINDOW_EX_STYLE,
        WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPED, WTS_SESSION_LOCK,
    };

    const SUSPEND_CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
    static APP: OnceLock<tauri::AppHandle<tauri::Wry>> = OnceLock::new();

    pub(super) fn observe(app: tauri::AppHandle<tauri::Wry>) {
        if APP.set(app).is_err() {
            return;
        }
        let class = w!("FacetsSessionEvents");
        let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else {
            eprintln!("session event window unavailable");
            return;
        };
        let registration = WNDCLASSW {
            lpfnWndProc: Some(session_event),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        unsafe { RegisterClassW(&registration) };
        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                w!(""),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }) else {
            eprintln!("session event window unavailable");
            return;
        };
        if unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }.is_err() {
            eprintln!("session lock notifications unavailable");
        }
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        unsafe {
            let _ = WTSUnRegisterSessionNotification(hwnd);
            let _ = DestroyWindow(hwnd);
        }
    }

    unsafe extern "system" fn session_event(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let Some(app) = APP.get() else {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        };
        match (message, wparam.0 as u32) {
            (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => super::lock_after_screen_lock(app),
            (WM_POWERBROADCAST, PBT_APMSUSPEND) => {
                let (done_tx, done_rx) = mpsc::sync_channel(1);
                let close_app = app.clone();
                facets_sync::launch(async move {
                    crate::hosts::close_runtime_data_from_host(&close_app).await;
                    let _ = done_tx.send(());
                });
                let deadline = facets_clock_entropy::monotonic_now() + SUSPEND_CLOSE_TIMEOUT;
                let _ = facets_clock_entropy::recv_until(&done_rx, deadline);
            }
            (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => super::reconcile_after_wake(app),
            _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
        LRESULT(1)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn observe_system_sleep_and_screen_lock(_app: &tauri::AppHandle<tauri::Wry>) {}
