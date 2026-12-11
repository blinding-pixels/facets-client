#[path = "native/app_nap_while_sending.rs"]
mod app_nap_while_sending;
#[path = "native/application_terminate_handshake.rs"]
pub(crate) mod application_terminate_handshake;
#[path = "native/deep_links.rs"]
mod deep_links;
#[path = "native/desktop_native_device_link.rs"]
mod device_link;
#[path = "native/document_pdf_print.rs"]
mod document_pdf_print;
#[path = "native/drop_position.rs"]
mod drop_position;
#[path = "native/external_url.rs"]
mod external_url;
#[path = "native/desktop_native_manual_verification.rs"]
mod manual_verification;
#[path = "native/menu_placement.rs"]
mod menu_placement;
#[path = "native/quit_with_unsent_work_dialog.rs"]
mod quit_with_unsent_work_dialog;
#[path = "native/desktop_native_recovery_phrase.rs"]
mod recovery_phrase;
#[path = "native/system_power_sleep_close.rs"]
pub(crate) mod system_power_sleep_close;
#[path = "native/system_sleep_and_screen_lock.rs"]
mod system_sleep_and_screen_lock;
#[path = "native/updater_dialog.rs"]
mod updater_dialog;
#[path = "native/windows/mod.rs"]
pub(crate) mod windows;

pub(crate) use app_nap_while_sending::*;
pub(crate) use application_terminate_handshake::{
    answer_application_terminate_with_quit_close, reply_to_application_terminate,
};
pub(crate) use deep_links::{acquire_single_instance_or_forward_and_exit, with_deep_links};
pub(crate) use device_link::*;
pub(crate) use document_pdf_print::print_webview_to_pdf;
pub(crate) use drop_position::drop_position_scale;
pub(crate) use external_url::open_external_url;
pub(crate) use manual_verification::*;
pub(crate) use menu_placement::{place_application_menu_items, sidebar_shortcut_accelerator};
pub(crate) use quit_with_unsent_work_dialog::*;
pub(crate) use recovery_phrase::*;
pub(crate) use system_power_sleep_close::observe_system_power_for_sleep_close;
pub(crate) use system_sleep_and_screen_lock::*;
pub(crate) use updater_dialog::*;
#[allow(
    unused_imports,
    reason = "called from non-macOS builds of hosts/background_notifications.rs"
)]
pub(crate) use windows::build_background_notification_bridge;
