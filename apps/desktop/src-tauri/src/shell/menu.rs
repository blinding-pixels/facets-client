use tauri::{
    menu::{Menu, MenuEvent, MenuItem, Submenu},
    AppHandle, Emitter, Manager, Runtime,
};

use crate::shell::{OPEN_FEEDBACK_EVENT, OPEN_LEGAL_NOTICES_EVENT};

pub(crate) const CHECK_FOR_UPDATES_MENU_ID: &str = "facets-check-for-updates";
pub(crate) const LEGAL_NOTICES_MENU_ID: &str = "facets-open-legal-notices";
pub(crate) const QUIT_MENU_ID: &str = "facets-quit";
pub(crate) const PRODUCT_FEEDBACK_MENU_ID: &str = "facets-product-feedback";
pub(crate) const REPORT_PROBLEM_MENU_ID: &str = "facets-report-problem";

pub(crate) fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    let check_for_updates = MenuItem::with_id(
        app,
        CHECK_FOR_UPDATES_MENU_ID,
        "Check for Updates…",
        true,
        None::<&str>,
    )?;
    let legal_notices = MenuItem::with_id(
        app,
        LEGAL_NOTICES_MENU_ID,
        "Open Source Licenses…",
        true,
        None::<&str>,
    )?;
    let product_feedback = MenuItem::with_id(
        app,
        PRODUCT_FEEDBACK_MENU_ID,
        "Product feedback…",
        true,
        None::<&str>,
    )?;
    let report_problem = MenuItem::with_id(
        app,
        REPORT_PROBLEM_MENU_ID,
        "Report a problem…",
        true,
        None::<&str>,
    )?;
    menu.append(&Submenu::with_items(
        app,
        "Feedback",
        true,
        &[&product_feedback, &report_problem],
    )?)?;

    crate::native::place_application_menu_items(app, &menu, &check_for_updates, &legal_notices)?;

    Ok(menu)
}

pub(crate) fn handle_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let feedback_kind = if event.id() == PRODUCT_FEEDBACK_MENU_ID {
        Some(crate::desktop_commands::FeedbackKindDto::Feedback)
    } else if event.id() == REPORT_PROBLEM_MENU_ID {
        Some(crate::desktop_commands::FeedbackKindDto::Problem)
    } else {
        None
    };
    if let Some(kind) = feedback_kind {
        let window = match crate::shell::ensure_main_window(app) {
            Ok(window) => window,
            Err(error) => {
                crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                    &app.state::<facets_runtime::FacetsRuntime>(),
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_OPEN,
                    &error,
                );
                return;
            }
        };
        if let Err(error) = crate::shell::show_and_focus_window(&window) {
            crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                &app.state::<facets_runtime::FacetsRuntime>(),
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_FOCUS,
                &error,
            );
            return;
        }
        if let Err(error) = window.emit(OPEN_FEEDBACK_EVENT, kind) {
            crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                &app.state::<facets_runtime::FacetsRuntime>(),
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_EVENT_EMIT,
                &error,
            );
        }
        return;
    }

    if event.id() == CHECK_FOR_UPDATES_MENU_ID {
        crate::hosts::check_for_updates(app.clone(), true);
        return;
    }

    if event.id() == QUIT_MENU_ID {
        app.exit(0);
        return;
    }

    if event.id() != LEGAL_NOTICES_MENU_ID {
        return;
    }

    if let Err(error) = app.emit(OPEN_LEGAL_NOTICES_EVENT, ()) {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &app.state::<facets_runtime::FacetsRuntime>(),
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_LEGAL_NOTICES_EVENT_EMIT,
            &error,
        );
    }
}
