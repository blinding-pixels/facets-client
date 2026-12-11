use super::DesktopCommandHost;
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) fn facets_shell_open_legal_page(
    app: tauri::AppHandle<Wry>,
    page: facets_ipc::LegalPageKindDto,
) -> bool {
    facets_host::facets_shell_open_legal_page(&DesktopCommandHost::new(&app), page)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_notification_sound_save(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::NotificationSoundSaveRequestDto,
) -> facets_ipc::NotificationSoundDto {
    facets_host::facets_notification_sound_save(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_shell_query_profile(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryShellProfileRequestDto,
) -> Result<facets_ipc::QueryShellProfileResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_host::facets_shell_query_profile(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_search_query(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QuerySearchRequestDto,
) -> Result<
    crate::diagnostics::MeasuredResponse<facets_ipc::QuerySearchResponseDto>,
    facets_ipc::OpaqueStoreErrorDto,
> {
    crate::diagnostics::measured_result!(
        &runtime,
        Search,
        facets_host::facets_search_query(&DesktopCommandHost::new(&app), request),
        |response| response.results.len() as u64
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_shell_mark_notification_read(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::MarkShellNotificationReadRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    facets_host::facets_shell_mark_notification_read(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_shell_dismiss_quick_thought(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DismissShellQuickThoughtRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    facets_host::facets_shell_dismiss_quick_thought(&DesktopCommandHost::new(&app), request)
}

#[derive(Debug, Clone, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MenuShortcutsRequestDto {
    enabled: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_window_set_menu_shortcuts(
    app: tauri::AppHandle<Wry>,
    items: tauri::State<'_, crate::shell::MenuShortcutItems<Wry>>,
    request: MenuShortcutsRequestDto,
) {
    items.enable_only(&app, &request.enabled);
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_app_install_update(app: tauri::AppHandle<Wry>) {
    crate::hosts::install_update_now(app).await;
}
