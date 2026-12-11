use tauri::{
    menu::{Menu, MenuItem, MenuItemKind},
    AppHandle, Runtime,
};

#[cfg(target_os = "macos")]
pub(crate) const fn sidebar_shortcut_accelerator() -> &'static str {
    "Cmd+Ctrl+S"
}

#[cfg(not(target_os = "macos"))]
pub(crate) const fn sidebar_shortcut_accelerator() -> &'static str {
    "Ctrl+Alt+S"
}

#[cfg(target_os = "macos")]
pub(crate) fn place_application_menu_items<R: Runtime>(
    app: &AppHandle<R>,
    menu: &Menu<R>,
    check_for_updates: &MenuItem<R>,
    legal_notices: &MenuItem<R>,
    settings: &MenuItem<R>,
) -> tauri::Result<()> {
    let app_menu = menu
        .items()?
        .into_iter()
        .next()
        .and_then(|item| match item {
            MenuItemKind::Submenu(submenu) => Some(submenu),
            _ => None,
        })
        .ok_or_else(|| {
            tauri::Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Facets app menu was not created",
            ))
        })?;

    let predefined_quit = app_menu
        .items()?
        .iter()
        .position(|item| match item {
            MenuItemKind::Predefined(item) => {
                item.text().is_ok_and(|text| text.starts_with("Quit"))
            }
            _ => false,
        })
        .ok_or_else(|| {
            tauri::Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Facets app menu has no Quit item",
            ))
        })?;
    app_menu.remove_at(predefined_quit)?;
    app_menu.append(&MenuItem::with_id(
        app,
        crate::shell::QUIT_MENU_ID,
        "Quit Facets",
        true,
        Some("CmdOrCtrl+Q"),
    )?)?;
    app_menu.insert(check_for_updates, 1)?;
    app_menu.insert(legal_notices, 3)?;
    app_menu.insert(settings, 3)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn place_application_menu_items<R: Runtime>(
    app: &AppHandle<R>,
    menu: &Menu<R>,
    check_for_updates: &MenuItem<R>,
    legal_notices: &MenuItem<R>,
    settings: &MenuItem<R>,
) -> tauri::Result<()> {
    if let Some(file_menu) = menu.items()?.into_iter().find_map(|item| match item {
        MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == "File") => {
            Some(submenu)
        }
        _ => None,
    }) {
        if let Some(predefined_quit) = file_menu.items()?.iter().position(|item| match item {
            MenuItemKind::Predefined(item) => item.text().is_ok_and(|text| {
                let normalized = text.replace('&', "");
                normalized.starts_with("Quit") || normalized.starts_with("Exit")
            }),
            _ => false,
        }) {
            file_menu.remove_at(predefined_quit)?;
        }
        file_menu.append(&MenuItem::with_id(
            app,
            crate::shell::QUIT_MENU_ID,
            "Quit Facets",
            true,
            Some("CmdOrCtrl+Q"),
        )?)?;
    }
    let help_menu = menu
        .get(tauri::menu::HELP_SUBMENU_ID)
        .and_then(|item| match item {
            MenuItemKind::Submenu(submenu) => Some(submenu),
            _ => None,
        })
        .ok_or_else(|| {
            tauri::Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Facets Help menu was not created",
            ))
        })?;

    help_menu.append(check_for_updates)?;
    help_menu.append(legal_notices)?;
    help_menu.append(settings)?;
    Ok(())
}
