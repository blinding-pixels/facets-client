#[cfg(target_os = "macos")]
mod macos {
    use std::path::Path;

    pub fn open_path_in_host(path: &Path) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let status = std::process::Command::new("open")
            .arg(path)
            .status()
            .map_err(|error| {
                crate::IoFailureSite::FilesExternalOpenMacosSpawn.class(error.kind())
            })?;
        super::command_status_result(
            status,
            crate::RuntimeDiagnosticErrorClass::FILES_EXTERNAL_OPEN_MACOS_EXIT_UNSUCCESSFUL,
        )
    }
}
#[cfg(any(target_os = "ios", target_os = "android"))]
mod mobile {
    use std::path::Path;

    pub fn open_path_in_host(path: &Path) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        if super::OPENER.get().is_some_and(|open| open(path)) {
            return Ok(());
        }
        Err(crate::RuntimeDiagnosticErrorClass::FILES_EXTERNAL_OPEN_IOS_UNAVAILABLE)
    }
}
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod unix_desktop {
    use std::path::Path;

    pub fn open_path_in_host(path: &Path) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let status = std::process::Command::new("xdg-open")
            .arg(path)
            .status()
            .map_err(|error| {
                crate::IoFailureSite::FilesExternalOpenUnixDesktopSpawn.class(error.kind())
            })?;
        super::command_status_result(
            status,
            crate::RuntimeDiagnosticErrorClass::FILES_EXTERNAL_OPEN_UNIX_DESKTOP_EXIT_UNSUCCESSFUL,
        )
    }
}
#[cfg(target_os = "windows")]
mod windows {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn open_path_in_host(path: &Path) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize > 32 {
            return Ok(());
        }
        Err(crate::RuntimeDiagnosticErrorClass::FILES_EXTERNAL_OPEN_WINDOWS_EXIT_UNSUCCESSFUL)
    }
}

#[cfg(target_os = "macos")]
pub use self::macos::open_path_in_host;
#[cfg(any(target_os = "ios", target_os = "android"))]
pub use self::mobile::open_path_in_host;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub use self::unix_desktop::open_path_in_host;
#[cfg(target_os = "windows")]
pub use self::windows::open_path_in_host;

type Opener = Box<dyn Fn(&std::path::Path) -> bool + Send + Sync>;

static OPENER: std::sync::OnceLock<Opener> = std::sync::OnceLock::new();

pub fn set_external_file_opener(opener: impl Fn(&std::path::Path) -> bool + Send + Sync + 'static) {
    let _ = OPENER.set(Box::new(opener));
}

pub fn export_folder_name() -> &'static str {
    if cfg!(target_os = "ios") {
        "Documents"
    } else {
        "Downloads"
    }
}

#[cfg(all(unix, not(any(target_os = "ios", target_os = "android"))))]
fn command_status_result(
    status: std::process::ExitStatus,
    diagnostic: crate::RuntimeDiagnosticErrorClass,
) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
    if status.success() {
        return Ok(());
    }

    Err(diagnostic)
}
