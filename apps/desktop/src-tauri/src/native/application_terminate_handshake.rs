#[cfg(target_os = "macos")]
pub(crate) mod macos {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
    use objc2_foundation::MainThreadMarker;
    use std::sync::OnceLock;

    pub(crate) const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    pub(crate) const QUIT_APPLICATION: u32 = u32::from_be_bytes(*b"quit");
    pub(crate) const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");

    static TERMINATING_APP: OnceLock<tauri::AppHandle<tauri::Wry>> = OnceLock::new();

    fn quit_ends_the_session() -> bool {
        let manager: Retained<AnyObject> =
            unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] };
        let event: Option<Retained<AnyObject>> = unsafe { msg_send![&*manager, currentAppleEvent] };
        event.is_some_and(|event| {
            let event_class: u32 = unsafe { msg_send![&*event, eventClass] };
            let event_id: u32 = unsafe { msg_send![&*event, eventID] };
            let reason: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*event, attributeDescriptorForKeyword: QUIT_REASON] };
            event_class == CORE_EVENT_CLASS && event_id == QUIT_APPLICATION && reason.is_some()
        })
    }

    extern "C-unwind" fn application_should_terminate(
        _delegate: &AnyObject,
        _selector: Sel,
        _sender: &AnyObject,
    ) -> NSApplicationTerminateReply {
        let Some(app) = TERMINATING_APP.get() else {
            return NSApplicationTerminateReply::TerminateNow;
        };
        match crate::hosts::handle_terminate_requested(app, quit_ends_the_session()) {
            crate::hosts::DesktopTerminateReply::Now => NSApplicationTerminateReply::TerminateNow,
            crate::hosts::DesktopTerminateReply::Later => {
                NSApplicationTerminateReply::TerminateLater
            }
            crate::hosts::DesktopTerminateReply::Cancel => {
                NSApplicationTerminateReply::TerminateCancel
            }
        }
    }

    pub(super) fn answer_terminate_on_main_thread(app: &tauri::AppHandle<tauri::Wry>) {
        let Some(main_thread) = MainThreadMarker::new() else {
            eprintln!("terminate handshake needs the main thread");
            return;
        };
        let Some(delegate) = NSApplication::sharedApplication(main_thread).delegate() else {
            eprintln!("terminate handshake has no application delegate");
            return;
        };
        if TERMINATING_APP.set(app.clone()).is_err() {
            return;
        }
        let delegate_object: &AnyObject = (*delegate).as_ref();
        let delegate_class: &AnyClass = delegate_object.class();
        let answer: extern "C-unwind" fn(
            &AnyObject,
            Sel,
            &AnyObject,
        ) -> NSApplicationTerminateReply = application_should_terminate;
        let added = unsafe {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(delegate_class).cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<
                    extern "C-unwind" fn(
                        &AnyObject,
                        Sel,
                        &AnyObject,
                    ) -> NSApplicationTerminateReply,
                    objc2::runtime::Imp,
                >(answer),
                c"Q@:@".as_ptr(),
            )
        };
        if !added.as_bool() {
            eprintln!("terminate handshake could not be installed");
        }
    }

    pub(super) fn reply_on_main_thread(should_terminate: bool) {
        if let Some(main_thread) = MainThreadMarker::new() {
            NSApplication::sharedApplication(main_thread)
                .replyToApplicationShouldTerminate(should_terminate);
        }
    }
}

pub(crate) fn answer_application_terminate_with_quit_close(app: &tauri::AppHandle<tauri::Wry>) {
    #[cfg(target_os = "macos")]
    macos::answer_terminate_on_main_thread(app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

pub(crate) fn reply_to_application_terminate(
    app: &tauri::AppHandle<tauri::Wry>,
    should_terminate: bool,
) {
    #[cfg(target_os = "macos")]
    if app
        .run_on_main_thread(move || macos::reply_on_main_thread(should_terminate))
        .is_err()
    {
        eprintln!("terminate reply could not reach the main thread");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, should_terminate);
}
