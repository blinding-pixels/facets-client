use tauri::{Manager, Wry};
use tauri_specta::{collect_commands, Builder as SpectaBuilder};

const SYNC_LINK_CALLBACK_FAILURE_MESSAGE: &str =
    "Link could not be completed. Please try again from your account.";

#[path = "account.rs"]
mod account;
#[path = "backup.rs"]
mod backup;
#[path = "capture_apply.rs"]
mod capture_apply;
#[path = "command_registry_bindings.rs"]
mod command_registry_bindings;
#[path = "desktop_command_error.rs"]
mod desktop_command_error;
#[path = "desktop_command_host.rs"]
mod desktop_command_host;
#[path = "feedback_delivery.rs"]
mod feedback;
pub(crate) use feedback::FeedbackKindDto;
#[path = "helpers.rs"]
mod helpers;
#[path = "ipc_response_validators.rs"]
mod ipc_response_validators;
#[path = "ordered_command_thread.rs"]
mod ordered_command_thread;
#[path = "status.rs"]
mod status;
#[path = "store_capture.rs"]
mod store_capture;
#[path = "sync_link.rs"]
mod sync_link;
#[path = "vault.rs"]
mod vault;
#[cfg(feature = "test-support")]
pub(crate) use account::execute_account_deletion;
#[cfg(feature = "test-support")]
pub(crate) use capture_apply::dispatch_capture_apply_via_shell;
pub(crate) use capture_apply::CaptureApplyBridge;
pub(crate) use desktop_command_error::DesktopCommandError;
pub(crate) use desktop_command_host::DesktopCommandHost;
pub(crate) use facets_host::DesktopSyncLinkCoordinator;
#[cfg(feature = "test-support")]
pub(crate) use home_spaces::{execute_local_bridge_membership_mutation, execute_space_deletion};
pub(crate) use ordered_command_thread::OrderedCommandThread;
pub(crate) use sync_link::handle_opened_url_strings;
pub(crate) use vault::{close_runtime_data_and_refresh, lock_facets_and_refresh};
#[path = "documents.rs"]
mod documents;
#[path = "files.rs"]
mod files;
#[path = "home_spaces.rs"]
mod home_spaces;
#[path = "shell_search.rs"]
mod shell_search;
#[path = "space_operational_surface.rs"]
mod space_operational_surface;

fn collect_command_registry() -> SpectaBuilder<Wry> {
    SpectaBuilder::<Wry>::new()
        .commands(collect_commands![
            feedback::facets_feedback_send,
            status::facets_backend_status,
            status::facets_background_status,
            status::facets_diagnostics_status,
            status::facets_diagnostics_prepare_problem_report,
            status::facets_diagnostics_record_web_event,
            account::facets_account_query_status,
            account::facets_account_open_billing,
            account::facets_account_query_settings,
            account::facets_account_query_devices,
            account::facets_account_query_storage,
            account::facets_account_remove_device,
            account::facets_account_add_device,
            account::facets_account_set_setting,
            account::facets_account_delete,
            account::facets_account_begin_bootstrap,
            account::facets_account_create_unlock_key,
            account::facets_account_reveal_recovery_phrase,
            account::facets_account_begin_manual_verification_for_member,
            account::facets_account_confirm_manual_verification,
            account::facets_account_save_profile_intent,
            account::facets_account_begin_profile_avatar_edit,
            account::facets_account_begin_profile_avatar_recrop,
            account::facets_account_commit_profile_avatar,
            account::facets_account_cancel_profile_avatar_edit,
            account::facets_account_update_profile_name,
            account::facets_account_finish_first_run_step,
            account::facets_account_remove_profile_avatar,
            backup::facets_backup_create_cloud,
            backup::facets_backup_query_cloud_status,
            backup::facets_backup_restore_from_cloud,
            backup::facets_backup_restore_from_native_file,
            backup::facets_backup_save_to_native_file,
            sync_link::facets_account_open_sync_link,
            sync_link::facets_account_poll_sync_link_outcome,
            vault::facets_vault_unlock,
            vault::facets_vault_recover_bootstrap,
            vault::facets_vault_link_this_device,
            vault::facets_vault_set_aside,
            vault::facets_vault_start_over,
            vault::facets_vault_move_here,
            vault::facets_vault_lock,
            vault::facets_window_pending_saves_flushed,
            shell_search::facets_window_set_menu_shortcuts,
            shell_search::facets_app_install_update,
            status::facets_sync_status,
            status::facets_sync_activity,
            status::facets_relay_status,
            store_capture::facets_preview_capture,
            store_capture::facets_warm_capture_parser,
            store_capture::facets_event_end_after_start_moves,
            store_capture::facets_submit_capture,
            store_capture::facets_capture_apply_via_shell,
            capture_apply::facets_capture_apply_via_shell_result,
            store_capture::facets_resolve_capture,
            store_capture::facets_record_capture_space,
            status::facets_app_runtime_snapshot_query,
            status::facets_app_runtime_generation_query,
            shell_search::facets_shell_open_legal_page,
            shell_search::facets_notification_sound_save,
            shell_search::facets_shell_query_profile,
            shell_search::facets_search_query,
            shell_search::facets_shell_mark_notification_read,
            shell_search::facets_shell_dismiss_quick_thought,
            home_spaces::facets_spaces_query_storage,
            documents::facets_documents_list_project_documents,
            documents::facets_documents_import_markdown_from_native_file,
            documents::facets_documents_export_to_native_file,
            documents::facets_documents_query_file_embeds,
            documents::facets_documents_embed_file,
            documents::facets_documents_embed_native_files,
            documents::facets_documents_create_project_document,
            documents::facets_documents_get_project_document,
            documents::facets_documents_save_document_update,
            documents::facets_documents_delete_project_document,
            files::facets_files_query_project_files,
            files::facets_files_query_space_files,
            files::facets_files_query_tree,
            files::facets_files_create_folder,
            files::facets_files_rename_node,
            files::facets_files_move_node,
            files::facets_files_move_node_to_trash,
            files::facets_files_restore_node_from_trash,
            files::facets_files_request_project_file_upload,
            files::facets_files_request_space_file_upload,
            files::facets_files_materialize,
            space_operational_surface::facets_space_operational_surfaces_load,
            space_operational_surface::facets_space_operational_day_load,
            space_operational_surface::facets_space_operational_surface_apply_mutation,
            files::facets_files_preview_decision,
            files::facets_files_open_externally,
            files::facets_files_export,
            files::facets_files_associate_file_with_project,
            files::facets_files_remove_file_from_project,
            files::facets_files_prepare_delete,
            files::facets_files_delete_permanently,
            files::facets_files_withdraw_upload,
            files::facets_files_create_share_link,
            files::facets_files_share_links,
            files::facets_files_copy_share_link,
            files::facets_files_revoke_share_link,
            home_spaces::facets_home_read_model_query,
            home_spaces::facets_spaces_read_model_query,
            home_spaces::facets_space_detail_query,
            home_spaces::facets_spaces_pending_invites_query,
            home_spaces::facets_spaces_own_member_returns_query,
            home_spaces::facets_spaces_member_returns_query,
            home_spaces::facets_spaces_approve_member_return,
            home_spaces::facets_spaces_accept_invite,
            home_spaces::facets_spaces_create_space,
            home_spaces::facets_spaces_create_project,
            home_spaces::facets_spaces_reorder_projects,
            home_spaces::facets_spaces_delete_project,
            home_spaces::facets_spaces_delete_space,
            home_spaces::facets_spaces_open_space,
            home_spaces::facets_spaces_forget_space,
            home_spaces::facets_spaces_open_paid_billing,
            home_spaces::facets_spaces_invite_member,
            home_spaces::facets_spaces_remove_member,
            home_spaces::facets_spaces_cancel_invite,
            home_spaces::facets_spaces_update_member_role,
            home_spaces::facets_spaces_retry_membership_action
        ])
        .dangerously_cast_bigints_to_number()
        .disable_serde_phases()
}

fn command_registry() -> SpectaBuilder<Wry> {
    std::thread::Builder::new()
        .name("facets-ipc-command-registry".to_string())
        .stack_size(128 * 1024 * 1024)
        .spawn(collect_command_registry)
        .expect("spawn command registry collector")
        .join()
        .expect("collect command registry")
}

pub(crate) fn export_command_registry(check: bool) {
    command_registry_bindings::export_command_registry(collect_command_registry, check);
}

pub(crate) fn register_commands(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    let registry = command_registry();
    let ordered_commands = OrderedCommandThread::start();
    builder
        .invoke_handler(
            ordered_commands
                .invoke_handler(refuse_commands_while_locked(registry.invoke_handler())),
        )
        .manage(ordered_commands)
}

fn refuse_commands_while_locked<R: tauri::Runtime>(
    dispatch: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let webview = invoke.message.webview_ref();
        if facets_host::refused_while_locked(
            invoke.message.command(),
            webview
                .try_state::<facets_runtime::FacetsRuntime>()
                .as_deref(),
        ) {
            invoke.resolver.reject(facets_host::LOCKED_COMMAND_REFUSAL);
            return true;
        }
        dispatch(invoke)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
