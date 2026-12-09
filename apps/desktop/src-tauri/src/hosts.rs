#[path = "hosts/desktop_hosts_background.rs"]
mod background;
#[path = "hosts/background_notification_submission.rs"]
mod background_notification_submission;
#[path = "hosts/background_notifications.rs"]
mod background_notifications;
#[cfg(feature = "test-support")]
#[path = "hosts/bridge.rs"]
mod bridge;
#[path = "hosts/desktop_hosts_document_search_reindex.rs"]
mod document_search_reindex;
#[path = "hosts/sync_service.rs"]
mod sync_service;
#[path = "hosts/updater.rs"]
mod updater;

pub(crate) use background::*;
pub(crate) use background_notifications::*;
#[cfg(feature = "test-support")]
pub(crate) use bridge::*;
pub(crate) use document_search_reindex::*;
pub(crate) use sync_service::*;
pub(crate) use updater::*;

pub(crate) fn tauri_runtime() -> tokio::runtime::Handle {
    tauri::async_runtime::handle().inner().clone()
}
