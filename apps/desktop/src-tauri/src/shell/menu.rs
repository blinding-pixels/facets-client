use facets_runtime::RuntimeDiagnosticErrorClass;
use tauri::{
    menu::{
        Menu, MenuEvent, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID,
    },
    AppHandle, Emitter, Manager, Runtime,
};

use crate::shell::{MENU_SHORTCUT_EVENT, OPEN_FEEDBACK_EVENT, OPEN_LEGAL_NOTICES_EVENT};

pub(crate) const CHECK_FOR_UPDATES_MENU_ID: &str = "facets-check-for-updates";
pub(crate) const LEGAL_NOTICES_MENU_ID: &str = "facets-open-legal-notices";
pub(crate) const QUIT_MENU_ID: &str = "facets-quit";
pub(crate) const PRODUCT_FEEDBACK_MENU_ID: &str = "facets-product-feedback";
pub(crate) const REPORT_PROBLEM_MENU_ID: &str = "facets-report-problem";

type Shortcut = (&'static str, &'static str, Option<&'static str>);
const SETTINGS_SHORTCUT: Shortcut = ("settings", "Settings…", Some("CmdOrCtrl+,"));
const FILE_SHORTCUTS: [Shortcut; 3] = [
    ("capture", "Capture…", Some("CmdOrCtrl+N")),
    ("new-document", "New Document…", Some("CmdOrCtrl+Shift+D")),
    ("upload-file", "Upload File…", Some("CmdOrCtrl+Shift+F")),
];
const EXPORT_SHORTCUTS: [Shortcut; 3] = [
    ("export-markdown", "Export as Markdown…", None),
    ("export-pdf", "Export as PDF…", None),
    ("export-word", "Export as Word Document…", None),
];
const SIDEBAR_SHORTCUT: Shortcut = (
    "sidebar",
    "Toggle Sidebar",
    Some(crate::native::sidebar_shortcut_accelerator()),
);
const GO_SHORTCUTS: [Shortcut; 4] = [
    ("home", "Home", Some("CmdOrCtrl+Shift+H")),
    ("search", "Search…", Some("CmdOrCtrl+K")),
    ("notifications", "Notifications", Some("CmdOrCtrl+Shift+B")),
    (
        "quick-thoughts",
        "Quick Thoughts",
        Some("CmdOrCtrl+Shift+T"),
    ),
];

pub(crate) struct MenuShortcutItems<R: Runtime>(Vec<MenuItem<R>>);

impl<R: Runtime> MenuShortcutItems<R> {
    pub(crate) fn enable_only(&self, app: &AppHandle<R>, enabled: &[String]) {
        for item in &self.0 {
            if let Err(error) =
                item.set_enabled(enabled.iter().any(|name| item.id() == name.as_str()))
            {
                crate::desktop_commands::DesktopCommandError::record_tauri_failure(
                    &app.state::<facets_runtime::FacetsRuntime>(),
                    RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_ENABLE,
                    &error,
                );
            }
        }
    }
}

fn menu_not_created(what: &str) -> tauri::Error {
    tauri::Error::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("Facets {what} was not created"),
    ))
}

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

    let mut shortcut_items = Vec::new();
    let mut shortcut_item = |(id, title, keys): Shortcut| {
        let item = MenuItem::with_id(app, id, title, false, keys)?;
        shortcut_items.push(item.clone());
        tauri::Result::Ok(item)
    };

    crate::native::place_application_menu_items(
        app,
        &menu,
        &check_for_updates,
        &legal_notices,
        &shortcut_item(SETTINGS_SHORTCUT)?,
    )?;

    let submenu = |name: &str| -> tauri::Result<Submenu<R>> {
        menu.items()?
            .into_iter()
            .find_map(|item| match item {
                MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == name) => {
                    Some(submenu)
                }
                _ => None,
            })
            .ok_or_else(|| menu_not_created(&format!("{name} menu")))
    };
    let file_menu = submenu("File")?;
    for (position, shortcut) in FILE_SHORTCUTS.into_iter().enumerate() {
        file_menu.insert(&shortcut_item(shortcut)?, position)?;
    }
    file_menu.insert(&PredefinedMenuItem::separator(app)?, FILE_SHORTCUTS.len())?;
    for (position, shortcut) in EXPORT_SHORTCUTS.into_iter().enumerate() {
        file_menu.insert(
            &shortcut_item(shortcut)?,
            FILE_SHORTCUTS.len() + 1 + position,
        )?;
    }
    file_menu.insert(
        &PredefinedMenuItem::separator(app)?,
        FILE_SHORTCUTS.len() + 1 + EXPORT_SHORTCUTS.len(),
    )?;
    let window_position = menu
        .items()?
        .iter()
        .position(|item| item.id() == WINDOW_SUBMENU_ID)
        .ok_or_else(|| menu_not_created("Window menu"))?;
    if let Ok(view_menu) = submenu("View") {
        view_menu.insert(&shortcut_item(SIDEBAR_SHORTCUT)?, 0)?;
        view_menu.insert(&PredefinedMenuItem::separator(app)?, 1)?;
    } else {
        let view_menu = Submenu::new(app, "View", true)?;
        view_menu.append(&shortcut_item(SIDEBAR_SHORTCUT)?)?;
        menu.insert(&view_menu, window_position)?;
    }

    let go_menu = Submenu::new(app, "Go", true)?;
    for shortcut in GO_SHORTCUTS {
        go_menu.append(&shortcut_item(shortcut)?)?;
    }
    let window_position = menu
        .items()?
        .iter()
        .position(|item| item.id() == WINDOW_SUBMENU_ID)
        .ok_or_else(|| menu_not_created("Window menu"))?;
    menu.insert(&go_menu, window_position)?;
    app.manage(MenuShortcutItems(shortcut_items));

    Ok(menu)
}

fn emit_to_main_window<R: Runtime, S: serde::Serialize + Clone>(
    app: &AppHandle<R>,
    event: &str,
    payload: S,
    [open, focus, emit]: [RuntimeDiagnosticErrorClass; 3],
) {
    let record = |class, error: &tauri::Error| {
        crate::desktop_commands::DesktopCommandError::record_tauri_failure(
            &app.state::<facets_runtime::FacetsRuntime>(),
            class,
            error,
        )
    };
    let window = match crate::shell::ensure_main_window(app) {
        Ok(window) => window,
        Err(error) => return record(open, &error),
    };
    if let Err(error) = crate::shell::show_and_focus_window(&window) {
        return record(focus, &error);
    }
    if let Err(error) = window.emit(event, payload) {
        record(emit, &error);
    }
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
        emit_to_main_window(
            app,
            OPEN_FEEDBACK_EVENT,
            kind,
            [
                RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_OPEN,
                RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_FOCUS,
                RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_EVENT_EMIT,
            ],
        );
        return;
    }

    if let Some((name, ..)) = FILE_SHORTCUTS
        .iter()
        .chain(&EXPORT_SHORTCUTS)
        .chain(&GO_SHORTCUTS)
        .chain([&SETTINGS_SHORTCUT, &SIDEBAR_SHORTCUT])
        .find(|(id, ..)| event.id() == *id)
    {
        emit_to_main_window(
            app,
            MENU_SHORTCUT_EVENT,
            *name,
            [
                RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_WINDOW_OPEN,
                RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_WINDOW_FOCUS,
                RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_EVENT_EMIT,
            ],
        );
        return;
    }

    if event.id() == CHECK_FOR_UPDATES_MENU_ID {
        crate::hosts::check_for_updates(app.clone(), crate::hosts::UpdateCheck::AskedFromMenu);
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
            RuntimeDiagnosticErrorClass::DESKTOP_LEGAL_NOTICES_EVENT_EMIT,
            &error,
        );
    }
}
