use super::SYNC_LINK_CALLBACK_FAILURE_MESSAGE;
use crate::shell::emit_app_status_toast;
use facets_host::{receive_sync_link_callback, SyncLinkCallback};
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_open_sync_link(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CreateSyncLinkChallengeRequestDto,
) -> facets_ipc::SyncLinkChallengeResultDto {
    facets_host::facets_account_open_sync_link(&super::DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_poll_sync_link_outcome(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::PollSyncLinkOutcomeRequestDto,
) -> facets_ipc::PollSyncLinkOutcomeResultDto {
    facets_host::facets_account_poll_sync_link_outcome(
        &super::DesktopCommandHost::new(&app),
        request,
    )
}

pub(crate) fn handle_opened_url_strings(app: &tauri::AppHandle<Wry>, urls: &[String]) {
    for url in urls {
        if receive_sync_link_callback(&super::DesktopCommandHost::new(app), url.as_str())
            == SyncLinkCallback::Refused
        {
            let _ = emit_sync_link_callback_failure_toast(app);
        }
    }
}

fn emit_sync_link_callback_failure_toast(app: &tauri::AppHandle<Wry>) -> tauri::Result<()> {
    emit_app_status_toast(app, SYNC_LINK_CALLBACK_FAILURE_MESSAGE)
}
