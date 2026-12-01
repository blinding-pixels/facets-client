#[cfg(any(target_os = "macos", target_os = "ios"))]
mod macos {
    use std::path::PathBuf;

    pub fn platform_runtime_state_root() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Facets")
                .join("runtime"),
        )
    }
}
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "ios")))]
mod unix_desktop {
    use std::path::PathBuf;

    pub fn platform_runtime_state_root() -> Option<PathBuf> {
        if let Some(root) = std::env::var_os("XDG_STATE_HOME") {
            return Some(PathBuf::from(root).join("facets").join("runtime"));
        }
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("facets")
                .join("runtime"),
        )
    }
}
#[cfg(target_os = "windows")]
mod windows {
    use std::path::PathBuf;

    pub fn platform_runtime_state_root() -> Option<PathBuf> {
        let root = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(root).join("Facets").join("runtime"))
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use self::macos::platform_runtime_state_root;
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "ios")))]
pub use self::unix_desktop::platform_runtime_state_root;
#[cfg(target_os = "windows")]
pub use self::windows::platform_runtime_state_root;
