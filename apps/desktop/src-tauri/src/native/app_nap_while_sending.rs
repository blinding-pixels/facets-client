#[cfg(target_os = "macos")]
mod macos {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};
    use std::cell::RefCell;

    thread_local! {
        static SENDING_ACTIVITY: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> =
            const { RefCell::new(None) };
    }

    pub(super) fn hold_activity_on_main_thread(unsent_work: bool) {
        SENDING_ACTIVITY.with(|activity| {
            let mut activity = activity.borrow_mut();
            match (unsent_work, activity.take()) {
                (true, None) => {
                    *activity = Some(
                        NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                            &NSString::from_str("Sending your changes"),
                        ),
                    );
                }
                (false, Some(token)) => unsafe {
                    NSProcessInfo::processInfo().endActivity(&token);
                },
                (_, held) => *activity = held,
            }
        });
    }
}

pub(crate) fn keep_awake_from_app_nap_while_sending(
    app: &tauri::AppHandle<tauri::Wry>,
    unsent_work: bool,
) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || macos::hold_activity_on_main_thread(unsent_work));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, unsent_work);
}
