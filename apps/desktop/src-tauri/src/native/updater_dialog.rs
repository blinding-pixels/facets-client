use facets_runtime::RuntimeDiagnosticErrorClass as Class;
use tauri_plugin_updater::Error;

pub(crate) async fn confirm_install_update(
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

pub(crate) async fn notify_up_to_date(current_version: &str) {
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

pub(crate) async fn notify_update_error(message: &str) {
    rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Update unavailable")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show()
        .await;
}

pub(crate) fn updater_error_cause(error: &Error) -> Class {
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
        #[cfg(target_os = "windows")]
        Error::Extract(_) => Class::DESKTOP_UPDATER_EXTRACT,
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
