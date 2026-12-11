use facets_runtime::{
    FacetsRuntime, RuntimeDiagnosticErrorClass as Class, RuntimeDiagnosticStage as Stage,
};
use tauri::{AppHandle, Manager, Runtime};

#[cfg(target_os = "windows")]
const MICROSOFT_STORE_PRODUCT_URL: &str = "ms-windows-store://pdp/?productid=9N7V9F6C4HV9";

pub(crate) fn with_updater<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    #[cfg(not(target_os = "windows"))]
    {
        builder.plugin(tauri_plugin_updater::Builder::new().build())
    }
    #[cfg(target_os = "windows")]
    {
        builder
    }
}

#[allow(dead_code, reason = "called from release builds of hosts/updater.rs")]
pub(crate) fn supports_background_update_checks() -> bool {
    !cfg!(target_os = "windows")
}

#[cfg(target_os = "windows")]
pub(crate) async fn run_platform_update_check<R: Runtime>(
    app: &AppHandle<R>,
    interactive: bool,
    _install_now: bool,
) {
    if !interactive {
        return;
    }
    if let Err(error) = crate::native::open_external_url(MICROSOFT_STORE_PRODUCT_URL) {
        drop(error);
        app.state::<FacetsRuntime>()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                "desktop-updater",
                Stage::DESKTOP_UPDATER_CHECK,
                Class::DESKTOP_UPDATER_PACKAGE_INSTALL,
                false,
            );
        notify_update_error(
            "Facets couldn't open Microsoft Store right now. Open Microsoft Store to check for updates.",
        )
        .await;
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) async fn run_platform_update_check<R: Runtime>(
    app: &AppHandle<R>,
    interactive: bool,
    install_now: bool,
) {
    use tauri_plugin_updater::UpdaterExt;

    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(error) => {
            record_updater_failure(app, Stage::DESKTOP_UPDATER_SETUP, &error);
            if interactive {
                notify_update_error("Automatic updates aren't available in this build.").await;
            }
            return;
        }
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let install = install_now
                || confirm_install_update(
                    &update.current_version,
                    &update.version,
                    update.body.as_deref(),
                )
                .await;
            if !install {
                return;
            }
            match update.download_and_install(|_, _| {}, || {}).await {
                Ok(()) => app.restart(),
                Err(error) => {
                    record_updater_failure(app, Stage::DESKTOP_UPDATER_INSTALL, &error);
                    notify_update_error(
                        "Facets couldn't download or verify the update. Try again in a moment.",
                    )
                    .await;
                }
            }
        }
        Ok(None) => {
            if interactive {
                notify_up_to_date(env!("CARGO_PKG_VERSION")).await;
            }
        }
        Err(error) => {
            record_updater_failure(app, Stage::DESKTOP_UPDATER_CHECK, &error);
            if interactive {
                notify_update_error(
                    "Facets couldn't check for updates right now. Check your internet connection and try again.",
                )
                .await;
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn record_updater_failure<R: Runtime>(
    app: &AppHandle<R>,
    stage: Stage,
    error: &tauri_plugin_updater::Error,
) {
    app.state::<FacetsRuntime>()
        .runtime_diagnostics_recorder()
        .record_runtime_local_failure("desktop-updater", stage, updater_error_cause(error), false);
}

#[cfg(not(target_os = "windows"))]
async fn confirm_install_update(
    current_version: &str,
    next_version: &str,
    notes: Option<&str>,
) -> bool {
    const INSTALL: &str = "Install and Restart";
    let mut description = format!(
        "You have Facets {current_version}. Facets will download the update, verify its signature, and restart."
    );
    if let Some(notes) = notes.map(str::trim).filter(|text| !text.is_empty()) {
        description.push_str("\n\n");
        description.push_str(notes);
    }
    rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title(format!("Facets {next_version} is available."))
        .set_description(description)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            INSTALL.to_string(),
            "Later".to_string(),
        ))
        .show()
        .await
        == rfd::MessageDialogResult::Custom(INSTALL.to_string())
}

#[cfg(not(target_os = "windows"))]
async fn notify_up_to_date(current_version: &str) {
    rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title("You're up to date.")
        .set_description(format!(
            "Facets {current_version} is the newest version available."
        ))
        .set_buttons(rfd::MessageButtons::Ok)
        .show()
        .await;
}

async fn notify_update_error(message: &str) {
    rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Update unavailable")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show()
        .await;
}

#[cfg(not(target_os = "windows"))]
fn updater_error_cause(error: &tauri_plugin_updater::Error) -> Class {
    use tauri_plugin_updater::Error;

    match error {
        Error::EmptyEndpoints => Class::DESKTOP_UPDATER_EMPTY_ENDPOINTS,
        Error::Io(_) => Class::DESKTOP_UPDATER_IO,
        Error::Semver(_) => Class::DESKTOP_UPDATER_SEMVER,
        Error::Serialization(_) => Class::DESKTOP_UPDATER_SERIALIZATION,
        Error::ReleaseNotFound => Class::DESKTOP_UPDATER_RELEASE_NOT_FOUND,
        Error::UnsupportedArch => Class::DESKTOP_UPDATER_UNSUPPORTED_ARCH,
        Error::UnsupportedOs => Class::DESKTOP_UPDATER_UNSUPPORTED_OS,
        Error::FailedToDetermineExtractPath => Class::DESKTOP_UPDATER_EXTRACT_PATH,
        Error::UrlParse(_) => Class::DESKTOP_UPDATER_URL_PARSE,
        Error::Reqwest(_) => Class::DESKTOP_UPDATER_REQUEST,
        Error::TargetNotFound(_) => Class::DESKTOP_UPDATER_TARGET_NOT_FOUND,
        Error::TargetsNotFound(_) => Class::DESKTOP_UPDATER_TARGETS_NOT_FOUND,
        Error::Network(_) => Class::DESKTOP_UPDATER_NETWORK,
        Error::Minisign(_) => Class::DESKTOP_UPDATER_MINISIGN,
        Error::Base64(_) => Class::DESKTOP_UPDATER_BASE64,
        Error::SignatureUtf8(_) => Class::DESKTOP_UPDATER_SIGNATURE_UTF8,
        Error::TempDirNotOnSameMountPoint => Class::DESKTOP_UPDATER_TEMP_DIR_MOUNT,
        Error::BinaryNotFoundInArchive => Class::DESKTOP_UPDATER_BINARY_NOT_IN_ARCHIVE,
        Error::TempDirNotFound => Class::DESKTOP_UPDATER_TEMP_DIR_NOT_FOUND,
        Error::AuthenticationFailed => Class::DESKTOP_UPDATER_AUTHENTICATION,
        Error::DebInstallFailed => Class::DESKTOP_UPDATER_DEB_INSTALL,
        Error::PackageInstallFailed => Class::DESKTOP_UPDATER_PACKAGE_INSTALL,
        Error::InvalidUpdaterFormat => Class::DESKTOP_UPDATER_INVALID_FORMAT,
        Error::Http(_) => Class::DESKTOP_UPDATER_HTTP,
        Error::InvalidHeaderValue(_) => Class::DESKTOP_UPDATER_INVALID_HEADER_VALUE,
        Error::InvalidHeaderName(_) => Class::DESKTOP_UPDATER_INVALID_HEADER_NAME,
        Error::FormatDate => Class::DESKTOP_UPDATER_FORMAT_DATE,
        Error::InsecureTransportProtocol => Class::DESKTOP_UPDATER_INSECURE_TRANSPORT,
        Error::Tauri(error) => {
            crate::desktop_commands::DesktopCommandError::tauri_error_cause(error)
        }
        _ => Class::DESKTOP_UPDATER_UNKNOWN_VARIANT,
    }
}
