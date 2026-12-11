#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "desktop_commands/mod.rs"]
mod desktop_commands;
#[path = "desktop_diagnostics.rs"]
mod diagnostics;
#[path = "hosts.rs"]
mod hosts;
#[path = "desktop_native.rs"]
mod native;
#[path = "platform_unlock.rs"]
mod platform_unlock;
#[path = "desktop_shell.rs"]
mod shell;

fn main() {
    facets_sync::set_process_runtime(hosts::tauri_runtime);
    #[cfg(feature = "perf-observers")]
    facets_host::diagnostics::start_native_bootstrap();
    if std::env::args_os().any(|argument| argument == "--generate-ipc-command-registry") {
        desktop_commands::export_command_registry(false);
        return;
    }
    #[cfg(feature = "test-support")]
    hosts::exit_if_cli_invocation();
    native::acquire_single_instance_or_forward_and_exit();

    let app = native::with_updater(native::with_deep_links(hosts::register(
        desktop_commands::register_commands(shell::register_file_embed_scheme(
            tauri::Builder::default(),
        )),
    )))
    .menu(shell::build)
    .on_menu_event(shell::handle_event)
    .build(tauri::generate_context!())
    .unwrap_or_else(|error| {
        desktop_commands::DesktopCommandError::tauri_error_cause(&error)
            .write_diagnostic_to_stderr();
        panic!("desktop-shell-build-failed");
    });
    app.run(|app, event| {
        hosts::handle_run_event(app, &event);
    });
}
