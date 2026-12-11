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

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::cell::Cell;
    use windows::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };

    thread_local! {
        static HOLDING_EXECUTION_STATE: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn hold_activity_on_main_thread(unsent_work: bool) {
        HOLDING_EXECUTION_STATE.with(|holding| {
            if holding.get() == unsent_work {
                return;
            }
            let flags = if unsent_work {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            unsafe {
                let _ = SetThreadExecutionState(flags);
            }
            holding.set(unsent_work);
        });
    }
}

pub(crate) fn keep_awake_from_app_nap_while_sending(
    app: &tauri::AppHandle<tauri::Wry>,
    unsent_work: bool,
) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || macos::hold_activity_on_main_thread(unsent_work));
    #[cfg(target_os = "windows")]
    let _ = app.run_on_main_thread(move || windows_impl::hold_activity_on_main_thread(unsent_work));
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let _ = (app, unsent_work);
}
