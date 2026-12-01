use tauri::{Runtime, Window};

pub(crate) fn drop_position_scale<R: Runtime>(window: &Window<R>) -> f64 {
    if cfg!(target_os = "macos") {
        1.0
    } else {
        window.scale_factor().unwrap_or(1.0)
    }
}
