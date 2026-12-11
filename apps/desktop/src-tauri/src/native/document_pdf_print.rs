#[cfg(target_os = "macos")]
mod macos {
    use objc2::{
        define_class, msg_send,
        rc::Retained,
        runtime::{AnyObject, Bool, ProtocolObject},
        sel, DefinedClass, MainThreadOnly,
    };
    use objc2_app_kit::{
        NSPrintInfo, NSPrintJobSavingURL, NSPrintOperation, NSPrintSaveJob,
        NSPrintingPaginationMode, NSWindow,
    };
    use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSURL};
    use objc2_web_kit::WKWebView;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use tokio::sync::oneshot;

    const PAGE_MARGIN: f64 = 54.0;

    define_class!(
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = RefCell<Option<oneshot::Sender<bool>>>]
        struct PdfPrintFinished;

        unsafe impl NSObjectProtocol for PdfPrintFinished {}

        impl PdfPrintFinished {
            #[unsafe(method(printOperationDidRun:success:contextInfo:))]
            fn print_operation_did_run(
                &self,
                _operation: &NSPrintOperation,
                success: Bool,
                _context: *mut c_void,
            ) {
                if let Some(finished) = self.ivars().borrow_mut().take() {
                    let _ = finished.send(success.as_bool());
                }
            }
        }
    );

    thread_local! {
        static PRINTING: RefCell<Option<Retained<PdfPrintFinished>>> = const { RefCell::new(None) };
    }

    pub(super) fn start_on_main_thread(
        webview: *mut c_void,
        window: *mut c_void,
        destination: &std::path::Path,
        finished: oneshot::Sender<bool>,
    ) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        let webview = unsafe { webview.cast::<WKWebView>().as_ref() };
        let window = unsafe { window.cast::<NSWindow>().as_ref() };
        let (Some(webview), Some(window), Some(url)) =
            (webview, window, NSURL::from_file_path(destination))
        else {
            return;
        };
        let info = NSPrintInfo::new();
        info.setJobDisposition(unsafe { NSPrintSaveJob });
        unsafe {
            info.dictionary()
                .setObject_forKey(url.as_ref(), ProtocolObject::from_ref(NSPrintJobSavingURL));
        }
        info.setTopMargin(PAGE_MARGIN);
        info.setBottomMargin(PAGE_MARGIN);
        info.setLeftMargin(PAGE_MARGIN);
        info.setRightMargin(PAGE_MARGIN);
        info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
        info.setVerticalPagination(NSPrintingPaginationMode::Automatic);
        info.setHorizontallyCentered(false);
        info.setVerticallyCentered(false);
        let operation = unsafe { webview.printOperationWithPrintInfo(&info) };
        operation.setShowsPrintPanel(false);
        operation.setShowsProgressPanel(false);
        if let Some(view) = operation.view() {
            view.setFrame(webview.bounds());
        }
        let delegate = PdfPrintFinished::alloc(main_thread).set_ivars(RefCell::new(Some(finished)));
        let delegate: Retained<PdfPrintFinished> = unsafe { msg_send![super(delegate), init] };
        let callback: &AnyObject = delegate.as_ref();
        unsafe {
            operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                window,
                Some(callback),
                Some(sel!(printOperationDidRun:success:contextInfo:)),
                std::ptr::null_mut(),
            );
        }
        PRINTING.with(|printing| printing.replace(Some(delegate)));
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::cell::RefCell;
    use std::os::windows::ffi::OsStrExt;
    use tokio::sync::oneshot;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2Environment6,
        ICoreWebView2_7,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows_core::{Interface, PCWSTR};

    const PAGE_MARGIN_INCHES: f64 = 0.75;

    pub(super) fn start_on_main_thread(
        controller: ICoreWebView2Controller,
        environment: ICoreWebView2Environment,
        destination: &std::path::Path,
        finished: oneshot::Sender<bool>,
    ) {
        let sender = RefCell::new(Some(finished));
        let webview = match unsafe { controller.CoreWebView2() }
            .and_then(|webview| webview.cast::<ICoreWebView2_7>())
        {
            Ok(webview) => webview,
            Err(error) => {
                drop(error);
                if let Some(tx) = sender.borrow_mut().take() {
                    let _ = tx.send(false);
                }
                return;
            }
        };
        let settings = match environment
            .cast::<ICoreWebView2Environment6>()
            .and_then(|env6| unsafe { env6.CreatePrintSettings() })
        {
            Ok(settings) => Some(settings),
            Err(error) => {
                drop(error);
                None
            }
        };
        if let Some(settings) = &settings {
            unsafe {
                let _ = settings.SetMarginTop(PAGE_MARGIN_INCHES);
                let _ = settings.SetMarginBottom(PAGE_MARGIN_INCHES);
                let _ = settings.SetMarginLeft(PAGE_MARGIN_INCHES);
                let _ = settings.SetMarginRight(PAGE_MARGIN_INCHES);
                let _ = settings.SetShouldPrintBackgrounds(true);
            }
        }
        let mut wide: Vec<u16> = destination.as_os_str().encode_wide().collect();
        wide.push(0);
        let callback =
            PrintToPdfCompletedHandler::create(Box::new(move |result, is_successful| {
                let ok = result.is_ok() && is_successful;
                if let Some(tx) = sender.borrow_mut().take() {
                    let _ = tx.send(ok);
                }
                Ok(())
            }));
        let started =
            unsafe { webview.PrintToPdf(PCWSTR(wide.as_ptr()), settings.as_ref(), &callback) };
        if started.is_err() {
            drop(callback);
        }
    }
}

pub(crate) async fn print_webview_to_pdf(
    app: &tauri::AppHandle<tauri::Wry>,
    window: tauri::WebviewWindow<tauri::Wry>,
    destination: std::path::PathBuf,
) -> bool {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        let (finished, printed) = tokio::sync::oneshot::channel();
        let started = window.with_webview(move |webview| {
            macos::start_on_main_thread(
                webview.inner(),
                webview.ns_window(),
                &destination,
                finished,
            );
        });
        if let Err(error) = started {
            crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                &app.state::<facets_runtime::FacetsRuntime>(),
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_DOCUMENT_PDF_WEBVIEW,
                &error,
            );
            return false;
        }
        printed.await.unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        let (finished, printed) = tokio::sync::oneshot::channel();
        let started = window.with_webview(move |webview| {
            windows_impl::start_on_main_thread(
                webview.controller(),
                webview.environment(),
                &destination,
                finished,
            );
        });
        if let Err(error) = started {
            crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                &app.state::<facets_runtime::FacetsRuntime>(),
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_DOCUMENT_PDF_WEBVIEW,
                &error,
            );
            return false;
        }
        printed.await.unwrap_or(false)
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let _ = (app, window, destination);
        false
    }
}
