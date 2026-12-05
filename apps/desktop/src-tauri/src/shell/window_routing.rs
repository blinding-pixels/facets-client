use facets_runtime::FacetsRuntime;
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub(crate) const BACKGROUND_STATUS_EVENT: &str = "facets://background-status";
pub(crate) const RUNTIME_STATUS_EVENT: &str = "facets://runtime-status";
pub(crate) const APP_STATUS_TOAST_EVENT: &str = "facets://app-status-toast";
pub(crate) const BACKGROUND_NOTIFICATION_ROUTE_EVENT: &str =
    "facets://background-notification-route";
pub(crate) const OPEN_FEEDBACK_EVENT: &str = "facets://open-feedback";
pub(crate) const OPEN_LEGAL_NOTICES_EVENT: &str = "facets://open-legal-notices";
pub(crate) const MENU_SHORTCUT_EVENT: &str = "facets://menu-shortcut";
pub(crate) const MAIN_WINDOW_LABEL: &str = "main";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopBackgroundNotificationRoutePayload {
    pub notification_id: String,
    pub route_path: String,
    pub space_id: Option<facets_sync::SpaceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopRuntimeStatusPayload {
    pub backend: facets_ipc::BackendStatusDto,
    pub background: facets_ipc::BackgroundStatusDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopAppStatusToastPayload {
    pub message: String,
}

pub(crate) fn emit_background_status<R: Runtime>(
    app: &AppHandle<R>,
    runtime: &FacetsRuntime,
) -> tauri::Result<()> {
    app.emit(
        BACKGROUND_STATUS_EVENT,
        facets_ipc::background_status_from_runtime(runtime),
    )
}

pub(crate) fn emit_runtime_status<R: Runtime>(
    app: &AppHandle<R>,
    runtime: &FacetsRuntime,
) -> tauri::Result<()> {
    app.emit(
        RUNTIME_STATUS_EVENT,
        DesktopRuntimeStatusPayload {
            backend: facets_ipc::status_from_runtime(runtime),
            background: facets_ipc::background_status_from_runtime(runtime),
        },
    )
}

pub(crate) fn emit_app_status_toast<R: Runtime>(
    app: &AppHandle<R>,
    message: &str,
) -> tauri::Result<()> {
    app.emit(
        APP_STATUS_TOAST_EVENT,
        DesktopAppStatusToastPayload {
            message: message.to_string(),
        },
    )
}

pub(crate) fn ensure_main_window<R: Runtime>(
    app: &AppHandle<R>,
) -> tauri::Result<WebviewWindow<R>> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        return Ok(window);
    }

    WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, WebviewUrl::default())
        .title("Facets")
        .inner_size(1440.0, 900.0)
        .min_inner_size(1024.0, 720.0)
        .build()
}

pub(crate) fn show_and_focus_window<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.show().inspect_err(|error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &window.state::<FacetsRuntime>(),
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_SHOW,
            error,
        )
    })?;
    window.unminimize().inspect_err(|error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &window.state::<FacetsRuntime>(),
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_UNMINIMIZE,
            error,
        )
    })?;
    window.set_focus().inspect_err(|error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &window.state::<FacetsRuntime>(),
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_SET_FOCUS,
            error,
        )
    })
}

pub(crate) fn route_background_notification_click<R: Runtime>(
    app: &AppHandle<R>,
    runtime: &FacetsRuntime,
    notification_id: &str,
) -> Result<(), &'static str> {
    let route = runtime
        .background()
        .background_notification_clicked(notification_id)
        .map_err(|error| {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_cause(
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_NOTIFICATION_ROUTE_LOOKUP,
                    error.diagnostic_class(),
                    false,
                );
            "background-notification-unavailable"
        })?;
    let window = ensure_main_window(app).map_err(|error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            runtime,
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_NOTIFICATION_ROUTE_WINDOW_OPEN,
            &error,
        );
        "window-open-failed"
    })?;
    show_and_focus_window(&window).map_err(|error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            runtime,
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_NOTIFICATION_ROUTE_WINDOW_FOCUS,
            &error,
        );
        "window-focus-failed"
    })?;
    window
        .emit(
            BACKGROUND_NOTIFICATION_ROUTE_EVENT,
            DesktopBackgroundNotificationRoutePayload {
                notification_id: route.notification_id,
                route_path: route.route_path,
                space_id: route.space_id,
            },
        )
        .map_err(|error| {
            crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                runtime,
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_NOTIFICATION_ROUTE_EMIT,
                &error,
            );
            "route-emit-failed"
        })
}
