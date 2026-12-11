use facets_runtime::FacetsRuntime;
use tauri::{AppHandle, ExitRequestApi, Manager, RunEvent, Window, WindowEvent, Wry};

use crate::hosts::BackgroundNotificationHost;
use crate::shell::DesktopRuntimeRefreshHost;
use crate::shell::{
    emit_app_status_toast, emit_background_status, emit_runtime_status, ensure_main_window,
    show_and_focus_window,
};

pub(crate) fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        .setup(|app| {
            crate::diagnostics::prepare(&app.handle().clone());
            let (runtime, orchestrator) =
                crate::platform_unlock::desktop_runtime_and_orchestrator_for_app(
                    match app.path().resource_dir() {
                        Ok(directory) => Some(directory),
                        Err(error) => {
                            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_BOOTSTRAP_RESOURCE_DIR.write_diagnostic_to_stderr();
                            crate::desktop_commands::DesktopCommandError::tauri_error_cause(&error).write_diagnostic_to_stderr();
                            None
                        }
                    },
                    match app.path().app_local_data_dir() {
                        Ok(directory) => Some(directory),
                        Err(error) => {
                            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_BOOTSTRAP_APP_DATA_DIR.write_diagnostic_to_stderr();
                            crate::desktop_commands::DesktopCommandError::tauri_error_cause(&error).write_diagnostic_to_stderr();
                            None
                        }
                    },
                );
            runtime.set_runtime_diagnostics_sink(std::sync::Arc::new(
                facets_host::diagnostics::DiagnosticsSink::new(crate::diagnostics::folder(
                    app.handle(),
                )),
            ));
            background_manage(app.handle(), runtime, orchestrator)?;
            lock_facets_after_host_panic(app.handle());
            let parser = match app.path().resource_dir() {
                Ok(resource_dir) => {
                    facets_ipc::CapturePreviewHost::new(resource_dir.join("capture-parser"))
                }
                Err(error) => {
                    crate::desktop_commands::DesktopCommandError::record_tauri_failure(&app.state::<FacetsRuntime>(), facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_CAPTURE_PARSER_RESOURCE_ROOT, &error);
                    facets_ipc::CapturePreviewHost::unavailable()
                }
            };
            let _ = app.manage(parser);
            let runtime = app.state::<FacetsRuntime>();
            facets_host::open_host_services(&crate::desktop_commands::DesktopCommandHost::new(app.handle()));
            let send_app = app.handle().clone();
            runtime
                .spaces()
                .observe_join_bundle_send_changes(std::sync::Arc::new(move || {
                    let runtime = send_app.state::<FacetsRuntime>();
                    let _ = emit_runtime_status(&send_app, &runtime);
                }));
            #[cfg(feature = "test-support")]
            crate::hosts::start_cli_bridge(app.handle(), &runtime);
            for label in app.webview_windows().keys() {
                runtime.background().background_attach_window(label);
            }
            sync_runtime_to_host(&app.handle().clone(), &runtime);
            runtime.attach_sync_service_hooks(crate::hosts::DesktopSyncServiceHooks(app.handle().clone()));
            crate::hosts::start_document_search_reindex_worker(app.handle());
            crate::hosts::start_background_update_checks(app.handle());
            crate::native::observe_system_sleep_and_screen_lock(app.handle());
            crate::native::observe_system_power_for_sleep_close(app.handle());
            crate::native::answer_application_terminate_with_quit_close(app.handle());
            #[cfg(feature = "perf-observers")]
            crate::diagnostics::record_native_startup(app.handle());
            Ok(())
        })
        .on_window_event(handle_window_event)
}

pub(crate) fn background_manage(
    app: &AppHandle<Wry>,
    runtime: FacetsRuntime,
    orchestrator: crate::platform_unlock::DesktopUnlockOrchestrator,
) -> Result<(), &'static str> {
    let diagnostics = runtime.runtime_diagnostics_recorder();
    let sync_service_host = runtime.sync_service_host().clone();
    app.manage(runtime);
    app.manage(orchestrator);
    app.manage(crate::native::NativeRecoveryCeremonyHost::new(diagnostics));
    app.manage(crate::desktop_commands::DesktopSyncLinkCoordinator::default());
    app.manage(DesktopRuntimeRefreshHost::default());
    app.manage(sync_service_host);
    app.manage(crate::desktop_commands::CaptureApplyBridge::default());
    app.manage(crate::shell::WindowSaveFlush::default());
    app.manage(crate::shell::DroppedFiles::default());
    let notification_host = BackgroundNotificationHost::new(app)?;
    if facets_ipc::query_account_status(&app.state::<FacetsRuntime>()).onboarding_complete {
        notification_host.ask_permission(app);
    }
    app.manage(notification_host);
    Ok(())
}

fn handle_window_event(window: &Window<Wry>, event: &WindowEvent) {
    let runtime = window.state::<FacetsRuntime>();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let window = window.clone();
            facets_sync::launch(async move {
                if crate::shell::save_and_hide_main_window(window.app_handle())
                    .await
                    .is_ok()
                {
                    crate::native::handle_lifecycle_event(
                        window.app_handle(),
                        crate::native::NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed,
                    );
                    let runtime = window.state::<FacetsRuntime>();
                    sync_runtime_to_host(window.app_handle(), &runtime);
                }
            });
        }
        WindowEvent::Destroyed => {
            crate::native::handle_lifecycle_event(
                window.app_handle(),
                crate::native::NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed,
            );
            runtime
                .background()
                .background_detach_window(window.label());
            sync_runtime_to_host(window.app_handle(), &runtime);
        }
        WindowEvent::Focused(true) => {
            runtime
                .background()
                .background_attach_window(window.label());
            sync_runtime_to_host(window.app_handle(), &runtime);
            if facets_host::returned_from_billing() {
                runtime.reread_paid_space_billing_on_return();
            }
        }
        WindowEvent::DragDrop(drop) => crate::shell::hand_dropped_files_to_webview(window, drop),
        _ => {}
    }
}

pub(crate) fn handle_run_event(app: &AppHandle<Wry>, event: &RunEvent) {
    match event {
        RunEvent::Resumed => {
            app.state::<facets_runtime::SyncServiceHost>()
                .request_sync();
        }
        RunEvent::ExitRequested { api, code, .. } => {
            handle_exit_requested(app, api, code.unwrap_or_default());
        }
        RunEvent::Exit => close_runtime_data_last_resort_on_process_exit(app),
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => open_urls(app, urls),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            restore_main_window(app);
        }
        _ => {}
    }
}

pub(crate) fn sync_runtime_to_host(
    app: &AppHandle<Wry>,
    runtime: &FacetsRuntime,
) -> facets_host::RuntimeRefresh {
    sync_runtime_to_host_with_refresh(app, runtime, facets_host::RuntimeRefresh::none())
}

pub(crate) async fn sync_runtime_to_host_async(
    app: &AppHandle<Wry>,
) -> Result<facets_host::RuntimeRefresh, &'static str> {
    sync_runtime_to_host_with_refresh_async(app, facets_host::RuntimeRefresh::none()).await
}

pub(crate) fn sync_runtime_to_host_with_refresh(
    app: &AppHandle<Wry>,
    runtime: &FacetsRuntime,
    refresh: facets_host::RuntimeRefresh,
) -> facets_host::RuntimeRefresh {
    let refresh = sync_runtime_to_host_without_sync_request_with_refresh(app, runtime, refresh);
    app.state::<facets_runtime::SyncServiceHost>()
        .request_sync();
    refresh
}

pub(crate) async fn sync_runtime_to_host_with_refresh_async(
    app: &AppHandle<Wry>,
    refresh: facets_host::RuntimeRefresh,
) -> Result<facets_host::RuntimeRefresh, &'static str> {
    let refresh_app = app.clone();
    let result = crate::shell::run_host_refresh_on_blocking_thread(
        app.state::<FacetsRuntime>().runtime_diagnostics_recorder(),
        move || {
            let runtime = refresh_app.state::<FacetsRuntime>();
            sync_runtime_to_host_without_sync_request_with_refresh(&refresh_app, &runtime, refresh)
        },
    )
    .await;
    app.state::<facets_runtime::SyncServiceHost>()
        .request_sync();
    result.map_err(crate::desktop_commands::DesktopCommandError::host_refresh_public_reason)
}

pub(crate) fn sync_runtime_to_host_without_sync_request_with_refresh(
    app: &AppHandle<Wry>,
    runtime: &FacetsRuntime,
    refresh: facets_host::RuntimeRefresh,
) -> facets_host::RuntimeRefresh {
    let publication_app = app.clone();
    facets_sync::launch(async move {
        let diagnostics = publication_app
            .state::<FacetsRuntime>()
            .runtime_diagnostics_recorder();
        crate::shell::run_host_refresh_on_blocking_thread(diagnostics, move || {
            let runtime = publication_app.state::<FacetsRuntime>();
            let refresh = facets_host::RuntimeRefresh::from_background(&runtime);
            present_runtime_to_host_with_refresh(&publication_app, &runtime, refresh)
        })
        .await
        .unwrap_or_else(|_recorded| std::process::abort());
    });
    present_runtime_to_host_with_refresh(app, runtime, refresh)
}

fn present_runtime_to_host_with_refresh(
    app: &AppHandle<Wry>,
    runtime: &FacetsRuntime,
    refresh: facets_host::RuntimeRefresh,
) -> facets_host::RuntimeRefresh {
    crate::native::reconcile_runtime_authority(app, runtime);
    let refresh_host = app.state::<DesktopRuntimeRefreshHost>();
    let mut refresh_cycle = refresh_host.begin_cycle();
    refresh_cycle.record_refresh(refresh);
    let notification_host = app.state::<BackgroundNotificationHost>();
    notification_host.sync_runtime_actions(app);
    let completions = runtime.files().drain_file_transfer_completions();
    let _ = runtime.authority().present_unless_locked(|| {
        if !runtime.background().host_authority_live() {
            return;
        }
        for completion in completions {
            let action = match completion.kind {
                facets_runtime::FileTransferCompletionKind::Upload => "Upload",
                facets_runtime::FileTransferCompletionKind::Download => "Download",
            };
            let _ = emit_app_status_toast(
                app,
                &format!("{action} complete for {}.", completion.display_name),
            );
        }
    });
    let _ = emit_background_status(app, runtime);
    let _ = emit_runtime_status(app, runtime);
    crate::native::keep_awake_from_app_nap_while_sending(
        app,
        !runtime.sync_service_status().unsent_work.is_empty(),
    );
    refresh_cycle.drain(app)
}

pub(crate) async fn present_runtime_to_host_with_refresh_async(
    app: &AppHandle<Wry>,
    refresh: facets_host::RuntimeRefresh,
) -> Result<facets_host::RuntimeRefresh, &'static str> {
    let app = app.clone();
    crate::shell::run_host_refresh_on_blocking_thread(
        app.state::<FacetsRuntime>().runtime_diagnostics_recorder(),
        move || {
            let runtime = app.state::<FacetsRuntime>();
            present_runtime_to_host_with_refresh(&app, &runtime, refresh)
        },
    )
    .await
    .map_err(crate::desktop_commands::DesktopCommandError::host_refresh_public_reason)
}

pub(crate) fn open_urls(app: &AppHandle<Wry>, urls: &[reqwest::Url]) {
    let url_strings: Vec<String> = urls.iter().map(|url| url.as_str().to_owned()).collect();
    open_url_strings(app, &url_strings);
}

pub(crate) fn open_url_strings(app: &AppHandle<Wry>, urls: &[String]) {
    restore_main_window(app);
    crate::desktop_commands::handle_opened_url_strings(app, urls);
}

fn restore_main_window(app: &AppHandle<Wry>) {
    match ensure_main_window(app) {
        Ok(window) => {
            if let Err(error) = show_and_focus_window(&window) {
                crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                    &app.state::<FacetsRuntime>(),
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MAIN_WINDOW_PRESENTATION,
                    &error,
                );
            }
            let runtime = app.state::<FacetsRuntime>();
            runtime
                .background()
                .background_attach_window(window.label());
            sync_runtime_to_host(app, &runtime);
        }
        Err(error) => crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &app.state::<FacetsRuntime>(),
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MAIN_WINDOW_RESTORE,
            &error,
        ),
    }
}

fn handle_exit_requested(app: &AppHandle<Wry>, api: &ExitRequestApi, exit_code: i32) {
    if app
        .state::<facets_runtime::SyncServiceHost>()
        .exit_cleanup_completed()
    {
        return;
    }
    api.prevent_exit();
    if !app
        .state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
        .core
        .begin_process_exit()
    {
        return;
    }
    let app = app.clone();
    facets_sync::launch(async move {
        quit_after_confirmation(app, DesktopQuitEnd::Exit(exit_code)).await;
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesktopTerminateReply {
    Now,
    Later,
    Cancel,
}

pub(crate) fn handle_terminate_requested(
    app: &AppHandle<Wry>,
    session_ending: bool,
) -> DesktopTerminateReply {
    if app
        .state::<facets_runtime::SyncServiceHost>()
        .exit_cleanup_completed()
    {
        return DesktopTerminateReply::Now;
    }
    let orchestrator = &app
        .state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
        .core;
    let app = app.clone();
    if session_ending {
        orchestrator.begin_session_ending_process_exit();
        facets_sync::launch(async move {
            close_runtime_data(&app, DesktopDataClose::Quit).await;
            crate::native::reply_to_application_terminate(&app, true);
        });
        return DesktopTerminateReply::Later;
    }
    if !orchestrator.begin_process_exit() {
        return DesktopTerminateReply::Cancel;
    }
    facets_sync::launch(async move {
        quit_after_confirmation(app, DesktopQuitEnd::ReplyToTerminate).await;
    });
    DesktopTerminateReply::Later
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DesktopQuitEnd {
    Exit(i32),
    ReplyToTerminate,
}

impl DesktopQuitEnd {
    fn quit(self, app: &AppHandle<Wry>) {
        match self {
            Self::Exit(exit_code) => app.exit(exit_code),
            Self::ReplyToTerminate => crate::native::reply_to_application_terminate(app, true),
        }
    }

    fn stay(self, app: &AppHandle<Wry>) {
        let quit_still_owned = app
            .state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
            .core
            .finish_cancelled_process_exit(|| restore_main_window(app));
        if quit_still_owned && self == Self::ReplyToTerminate {
            crate::native::reply_to_application_terminate(app, false);
        }
    }
}

async fn quit_after_confirmation(app: AppHandle<Wry>, end: DesktopQuitEnd) {
    let unsent_app = app.clone();
    let unsent = facets_sync::run_blocking(move || {
        unsent_app
            .state::<FacetsRuntime>()
            .has_unsent_retryable_work()
    })
    .await
    .unwrap_or(true);
    if unsent && !crate::native::confirm_quit_with_unsent_work().await {
        end.stay(&app);
        return;
    }
    let report = close_runtime_data(&app, DesktopDataClose::Quit).await;
    let runtime = app.state::<FacetsRuntime>();
    let _ = emit_background_status(&app, &runtime);
    let _ = emit_runtime_status(&app, &runtime);
    if report.status == facets_runtime::RuntimeCommandStatus::Applied {
        end.quit(&app);
    } else {
        end.stay(&app);
    }
}

fn close_runtime_data_last_resort_on_process_exit(app: &AppHandle<Wry>) {
    if app
        .state::<facets_runtime::SyncServiceHost>()
        .exit_cleanup_completed()
    {
        return;
    }
    let app = app.clone();
    wait_for_native_close(async move {
        close_runtime_data_after_window_save(&app, DesktopDataClose::Quit).await;
    });
}

fn lock_facets_after_host_panic(app: &AppHandle<Wry>) {
    static HOST_PANIC_CLOSE_IN_FLIGHT: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    struct HostPanicCloseInFlight;
    impl Drop for HostPanicCloseInFlight {
        fn drop(&mut self) {
            HOST_PANIC_CLOSE_IN_FLIGHT.store(false, std::sync::atomic::Ordering::Release);
        }
    }
    let app = app.clone();
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        previous_hook(panic_info);
        if HOST_PANIC_CLOSE_IN_FLIGHT.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _in_flight = HostPanicCloseInFlight;
            close_runtime_data_from_host(&app).await;
        });
    }));
}

pub(crate) async fn close_runtime_data_from_host(app: &AppHandle<Wry>) {
    let runtime = app.state::<FacetsRuntime>();
    app.state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
        .core
        .lock_presentation(&runtime);
    let _ = emit_runtime_status(app, &runtime);
    runtime
        .authority()
        .close_data_behind_lock(|| crate::desktop_commands::close_runtime_data_and_refresh(app))
        .await;
}

fn wait_for_native_close(close: impl std::future::Future<Output = ()> + Send + 'static) {
    let (closed, wait_for_close) = std::sync::mpsc::channel();
    facets_sync::launch(async move {
        close.await;
        let _ = closed.send(());
    });
    let _ = wait_for_close.recv_timeout(NATIVE_CLOSE_LIMIT);
}

const NATIVE_CLOSE_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) fn lock_facets(app: &AppHandle<Wry>) -> facets_runtime::RuntimeCommandReport {
    facets_host::lock_presentation_now(&crate::desktop_commands::DesktopCommandHost::new(app))
}

pub(crate) fn before_presentation_lock(app: &AppHandle<Wry>) {
    crate::native::handle_lifecycle_event(
        app,
        crate::native::NativeRecoveryCeremonyLifecycleEvent::VaultLocked,
    );
}

pub(crate) fn after_presentation_lock(app: &AppHandle<Wry>) {
    let runtime = app.state::<FacetsRuntime>();
    let _ = emit_runtime_status(app, &runtime);
    let (_, _, locked_generation) = runtime.authority().presented_authority_snapshot();
    if runtime.authority().presentation_locked() {
        let app = app.clone();
        facets_sync::launch(async move {
            close_data_when_login_ends(app, locked_generation).await;
        });
    }
}

async fn close_data_when_login_ends(app: AppHandle<Wry>, locked_generation: u64) {
    app.state::<FacetsRuntime>()
        .hold_lock_until_login_ends(locked_generation, || {
            crate::desktop_commands::close_runtime_data_and_refresh(&app)
        })
        .await;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesktopDataClose {
    Close,
    Quit,
}

pub(crate) async fn close_runtime_data(
    app: &AppHandle<Wry>,
    close: DesktopDataClose,
) -> facets_runtime::RuntimeCommandReport {
    crate::shell::save_window_batch_before_close(app).await;
    close_runtime_data_after_window_save(app, close).await
}

async fn close_runtime_data_after_window_save(
    app: &AppHandle<Wry>,
    close: DesktopDataClose,
) -> facets_runtime::RuntimeCommandReport {
    crate::native::handle_lifecycle_event(
        app,
        match close {
            DesktopDataClose::Close => {
                crate::native::NativeRecoveryCeremonyLifecycleEvent::VaultLocked
            }
            DesktopDataClose::Quit => crate::native::NativeRecoveryCeremonyLifecycleEvent::Quit,
        },
    );
    let runtime = app.state::<FacetsRuntime>();
    let sync_host = app.state::<facets_runtime::SyncServiceHost>();
    let orchestrator = &app
        .state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
        .core;
    if close == DesktopDataClose::Close {
        return orchestrator.close_data(&runtime).await;
    }
    runtime.stop_product_sync_service("process-exit");
    let report = orchestrator
        .prepare_for_process_exit_after_ceremony(&runtime)
        .await;
    if report.status == facets_runtime::RuntimeCommandStatus::Applied {
        sync_host.mark_exit_cleanup_completed();
    } else {
        runtime.resume_product_sync_service_after_cancelled_exit();
        sync_host.request_sync();
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use std::time::Duration;

    #[test]
    fn a_native_close_waits_on_a_plain_thread_and_never_past_its_limit() {
        facets_sync::set_process_runtime(crate::hosts::tauri_runtime);
        let closed = Arc::new(AtomicBool::new(false));
        let finishing = Arc::clone(&closed);
        wait_for_native_close(async move {
            facets_clock_entropy::sleep(Duration::from_millis(50)).await;
            finishing.store(true, Ordering::Release);
        });
        assert!(
            closed.load(Ordering::Acquire),
            "the native close waits for the data close to finish"
        );

        let started = facets_clock_entropy::monotonic_now();
        wait_for_native_close(std::future::pending());
        assert!(
            started.elapsed() < NATIVE_CLOSE_LIMIT + Duration::from_secs(1),
            "a close that cannot finish must not hold sleep or exit past its limit"
        );
    }
}
