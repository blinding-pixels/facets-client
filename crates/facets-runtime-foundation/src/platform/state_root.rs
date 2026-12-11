use std::path::PathBuf;
use std::sync::OnceLock;

static ANDROID_STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();

pub fn set_android_state_root(path: PathBuf) {
    let _ = ANDROID_STATE_ROOT.set(path);
}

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

    pub fn platform_notification_sound_dir() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join("Library").join("Sounds"))
    }
}
#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;

    pub fn platform_runtime_state_root() -> Option<PathBuf> {
        super::ANDROID_STATE_ROOT.get().cloned()
    }

    pub fn platform_notification_sound_dir() -> Option<PathBuf> {
        None
    }
}
#[cfg(all(
    unix,
    not(target_os = "macos"),
    not(target_os = "ios"),
    not(target_os = "android")
))]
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

    pub fn platform_notification_sound_dir() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join("Library").join("Sounds"))
    }
}
#[cfg(target_os = "windows")]
mod windows {
    use std::path::PathBuf;

    pub fn platform_runtime_state_root() -> Option<PathBuf> {
        let root = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(root).join("Facets").join("runtime"))
    }

    pub fn platform_notification_sound_dir() -> Option<PathBuf> {
        let root = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(root).join("Facets").join("sounds"))
    }
}

#[cfg(target_os = "android")]
pub use self::android::{platform_notification_sound_dir, platform_runtime_state_root};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use self::macos::{platform_notification_sound_dir, platform_runtime_state_root};
#[cfg(all(
    unix,
    not(target_os = "macos"),
    not(target_os = "ios"),
    not(target_os = "android")
))]
pub use self::unix_desktop::{platform_notification_sound_dir, platform_runtime_state_root};
#[cfg(target_os = "windows")]
pub use self::windows::{platform_notification_sound_dir, platform_runtime_state_root};
