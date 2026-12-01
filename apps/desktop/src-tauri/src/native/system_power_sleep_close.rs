#[cfg(target_os = "macos")]
pub(crate) mod macos {
    use core_foundation::base::TCFType;
    use core_foundation::runloop::{
        kCFRunLoopDefaultMode, CFRunLoop, CFRunLoopSource, CFRunLoopSourceRef,
    };
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    pub(crate) const SYSTEM_CAN_SLEEP: u32 = 0xE000_0270;
    pub(crate) const SYSTEM_WILL_SLEEP: u32 = 0xE000_0280;

    type SystemPowerCallback = extern "C" fn(*mut c_void, u32, u32, *mut c_void);

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IORegisterForSystemPower(
            refcon: *mut c_void,
            notify_port: *mut *mut c_void,
            callback: SystemPowerCallback,
            notifier: *mut u32,
        ) -> u32;
        fn IONotificationPortGetRunLoopSource(notify_port: *mut c_void) -> CFRunLoopSourceRef;
        fn IOAllowPowerChange(root_port: u32, notification_id: isize) -> i32;
    }

    pub(crate) struct SystemPowerSleepClose {
        app: tauri::AppHandle<tauri::Wry>,
        root_port: AtomicU32,
    }

    impl SystemPowerSleepClose {
        pub(crate) fn for_app(app: &tauri::AppHandle<tauri::Wry>) -> &'static Self {
            Box::leak(Box::new(Self {
                app: app.clone(),
                root_port: AtomicU32::new(0),
            }))
        }

        fn allow_power_change(&self, notification_id: isize) {
            unsafe {
                IOAllowPowerChange(self.root_port.load(Ordering::Acquire), notification_id);
            }
        }

        fn observe_on_power_thread(&'static self) {
            let mut notify_port = std::ptr::null_mut();
            let mut notifier = 0;
            let root_port = unsafe {
                IORegisterForSystemPower(
                    std::ptr::from_ref(self).cast_mut().cast(),
                    &mut notify_port,
                    system_power_changed,
                    &mut notifier,
                )
            };
            if root_port == 0 {
                eprintln!("system power registration unavailable");
                return;
            }
            self.root_port.store(root_port, Ordering::Release);
            let source = unsafe {
                CFRunLoopSource::wrap_under_get_rule(IONotificationPortGetRunLoopSource(
                    notify_port,
                ))
            };
            CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopDefaultMode });
            CFRunLoop::run_current();
        }
    }

    pub(crate) extern "C" fn system_power_changed(
        refcon: *mut c_void,
        _service: u32,
        message_type: u32,
        message_argument: *mut c_void,
    ) {
        let power: &'static SystemPowerSleepClose = unsafe { &*refcon.cast_const().cast() };
        let notification_id = message_argument as isize;
        match message_type {
            SYSTEM_CAN_SLEEP => power.allow_power_change(notification_id),
            SYSTEM_WILL_SLEEP => {
                tauri::async_runtime::spawn(async move {
                    crate::hosts::close_runtime_data_from_host(&power.app).await;
                    power.allow_power_change(notification_id);
                });
            }
            _ => {}
        }
    }

    pub(super) fn start_system_power_thread(app: &tauri::AppHandle<tauri::Wry>) {
        let power = SystemPowerSleepClose::for_app(app);
        if std::thread::Builder::new()
            .name("facets-system-power".to_string())
            .spawn(move || power.observe_on_power_thread())
            .is_err()
        {
            eprintln!("system power thread unavailable");
        }
    }
}

pub(crate) fn observe_system_power_for_sleep_close(app: &tauri::AppHandle<tauri::Wry>) {
    #[cfg(target_os = "macos")]
    macos::start_system_power_thread(app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}
