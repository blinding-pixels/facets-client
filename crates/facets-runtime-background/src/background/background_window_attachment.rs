use std::collections::BTreeSet;

use super::types::BackgroundKernelMode;

pub(crate) fn attach_window(attached_windows: &mut BTreeSet<String>, window_id: &str) {
    attached_windows.insert(window_id.to_string());
}

pub(crate) fn detach_window(attached_windows: &mut BTreeSet<String>, window_id: &str) {
    attached_windows.remove(window_id);
}

pub(crate) fn kernel_mode(
    attached_windows: &BTreeSet<String>,
    window_session_seen: bool,
    keepalive_active: bool,
) -> BackgroundKernelMode {
    if !attached_windows.is_empty() {
        BackgroundKernelMode::Attached
    } else if window_session_seen && keepalive_active {
        BackgroundKernelMode::Detached
    } else {
        BackgroundKernelMode::Inactive
    }
}
