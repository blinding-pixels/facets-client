#[cfg(target_os = "macos")]
pub(crate) fn observe_system_sleep_and_screen_lock(app: &tauri::AppHandle<tauri::Wry>) {
    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
    use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSString};
    use std::ptr::NonNull;
    use tauri::Manager;

    let reconcile_on_wake = {
        let app = app.clone();
        RcBlock::new(move |_notification: NonNull<NSNotification>| {
            app.state::<facets_runtime::FacetsRuntime>()
                .background()
                .request_background_reminder_reconciliation();
            app.state::<crate::hosts::BackgroundNotificationHost>()
                .sync_runtime_actions(&app);
        })
    };
    let lock_on_screen_lock = {
        let app = app.clone();
        RcBlock::new(move |_notification: NonNull<NSNotification>| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                crate::desktop_commands::lock_facets_and_refresh(&app).await;
            });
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

#[cfg(not(target_os = "macos"))]
pub(crate) fn observe_system_sleep_and_screen_lock(_app: &tauri::AppHandle<tauri::Wry>) {}
