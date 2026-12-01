pub(crate) fn open_external_url(url: &str) -> std::io::Result<()> {
    let status = {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open").arg(url).status()?
        }
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", url])
                .status()?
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
