#[cfg(target_os = "windows")]
fn open_external_url_windows(url: &str) -> std::io::Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let mut wide: Vec<u16> = OsStr::new(url).encode_wide().collect();
    wide.push(0);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other("external browser command failed"))
    }
}

pub(crate) fn open_external_url(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        open_external_url_windows(url)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let status = {
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("open").arg(url).status()?
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                std::process::Command::new("xdg-open").arg(url).status()?
            }
        };
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("external browser command failed"))
        }
    }
}
