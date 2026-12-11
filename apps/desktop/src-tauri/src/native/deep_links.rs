#[cfg(target_os = "windows")]
mod windows_impl {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::time::Duration;

    use tauri::{AppHandle, Wry};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW,
        GetMessageW, GetWindowThreadProcessId, RegisterClassW, SendMessageW, TranslateMessage, MSG,
        WINDOW_EX_STYLE, WM_COPYDATA, WNDCLASSW, WS_OVERLAPPED,
    };

    const SINGLE_INSTANCE_MUTEX: PCWSTR = w!("Local\\FacetsDesktopSingleInstance");
    const IPC_WINDOW_CLASS: PCWSTR = w!("FacetsDesktopSingleInstanceClass");
    const IPC_WINDOW_TITLE: PCWSTR = w!("FacetsDesktopSingleInstanceWindow");
    const COPYDATA_MAGIC: usize = 0x4641_4345_5453_0001;
    const FORWARD_RETRY_WINDOW: Duration = Duration::from_secs(3);
    const FORWARD_POLL_STEP: Duration = Duration::from_millis(50);

    struct OwnedMutexHandle(
        #[allow(
            dead_code,
            reason = "keeps the process-wide Win32 single-instance mutex handle alive until process exit"
        )]
        HANDLE,
    );
    unsafe impl Send for OwnedMutexHandle {}
    unsafe impl Sync for OwnedMutexHandle {}

    static INSTANCE_MUTEX: OnceLock<OwnedMutexHandle> = OnceLock::new();
    static IPC_APP: OnceLock<AppHandle<Wry>> = OnceLock::new();

    fn is_facets_url(candidate: &str) -> bool {
        candidate
            .get(..9)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("facets://"))
    }

    fn facets_urls_from_args() -> Vec<String> {
        std::env::args()
            .skip(1)
            .filter(|arg| is_facets_url(arg))
            .collect()
    }

    fn is_com_embedding_launch() -> bool {
        std::env::args().skip(1).any(|arg| {
            arg.eq_ignore_ascii_case("-Embedding") || arg.eq_ignore_ascii_case("/Embedding")
        })
    }

    fn parse_forwarded_urls(payload: &str) -> Vec<String> {
        payload
            .lines()
            .map(str::trim)
            .filter(|line| is_facets_url(line))
            .map(str::to_owned)
            .collect()
    }

    fn forward_to_existing_instance(urls: &[String]) {
        if urls.is_empty() && is_com_embedding_launch() {
            return;
        }
        let payload = urls.join("\n");
        let bytes = payload.as_bytes();
        let deadline = facets_clock_entropy::monotonic_now() + FORWARD_RETRY_WINDOW;
        let (_tx, rx) = std::sync::mpsc::channel::<()>();
        loop {
            let hwnd = unsafe { FindWindowW(IPC_WINDOW_CLASS, IPC_WINDOW_TITLE) };
            if let Ok(hwnd) = hwnd {
                if !hwnd.0.is_null() {
                    let mut pid: u32 = 0;
                    unsafe {
                        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
                        if pid != 0 {
                            let _ = AllowSetForegroundWindow(pid);
                        }
                        let cds = COPYDATASTRUCT {
                            dwData: COPYDATA_MAGIC,
                            cbData: u32::try_from(bytes.len()).unwrap_or(0),
                            lpData: bytes.as_ptr() as *mut c_void,
                        };
                        let _ = SendMessageW(
                            hwnd,
                            WM_COPYDATA,
                            Some(WPARAM(0)),
                            Some(LPARAM((&cds as *const COPYDATASTRUCT) as isize)),
                        );
                    }
                    return;
                }
            }
            let now = facets_clock_entropy::monotonic_now();
            if now >= deadline {
                return;
            }
            let step = (now + FORWARD_POLL_STEP).min(deadline);
            let _ = facets_clock_entropy::recv_until(&rx, step);
        }
    }

    pub(super) fn acquire_single_instance_or_forward_and_exit() {
        let mutex = match unsafe { CreateMutexW(None, false, SINGLE_INSTANCE_MUTEX) } {
            Ok(handle) => handle,
            Err(error) => {
                drop(error);
                return;
            }
        };
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already_exists {
            let urls = facets_urls_from_args();
            forward_to_existing_instance(&urls);
            std::process::exit(0);
        }
        let _ = INSTANCE_MUTEX.set(OwnedMutexHandle(mutex));
    }

    unsafe extern "system" fn ipc_window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_COPYDATA && lparam.0 != 0 {
            let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            if cds.dwData == COPYDATA_MAGIC {
                let payload = if cds.cbData > 0 && !cds.lpData.is_null() {
                    let slice = unsafe {
                        std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                    };
                    String::from_utf8_lossy(slice).into_owned()
                } else {
                    String::new()
                };
                if let Some(app) = IPC_APP.get().cloned() {
                    let urls = parse_forwarded_urls(&payload);
                    facets_sync::launch(async move {
                        crate::hosts::open_url_strings(&app, &urls);
                    });
                }
                return LRESULT(1);
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn run_ipc_message_loop() {
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW {
                lpfnWndProc: Some(ipc_window_proc),
                hInstance: instance.into(),
                lpszClassName: IPC_WINDOW_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                IPC_WINDOW_CLASS,
                IPC_WINDOW_TITLE,
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            );
            if hwnd.is_err() {
                return;
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    pub(super) fn with_deep_links(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder.plugin(
            tauri::plugin::Builder::<Wry>::new("facets-deep-links")
                .setup(|app, _| {
                    if IPC_APP.set(app.clone()).is_ok() {
                        facets_sync::run_blocking(run_ipc_message_loop);
                    }
                    Ok(())
                })
                .on_event(|app, event| {
                    if matches!(event, tauri::RunEvent::Ready) {
                        let urls = facets_urls_from_args();
                        if !urls.is_empty() {
                            crate::hosts::open_url_strings(app, &urls);
                        }
                    }
                })
                .build(),
        )
    }
}

pub(crate) fn acquire_single_instance_or_forward_and_exit() {
    #[cfg(target_os = "windows")]
    windows_impl::acquire_single_instance_or_forward_and_exit();
}

pub(crate) fn with_deep_links(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::with_deep_links(builder)
    }
    #[cfg(not(target_os = "windows"))]
    {
        builder
    }
}
