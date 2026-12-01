use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::{DragDropEvent, Emitter, EventTarget, Manager, Runtime, Window};

pub(crate) const FILES_DROPPED_EVENT: &str = "facets://files-dropped";

#[derive(Default)]
pub(crate) struct DroppedFiles {
    latest: Mutex<(u64, Vec<PathBuf>)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopFilesDroppedPayload {
    drop_id: String,
    x: f64,
    y: f64,
}

impl DroppedFiles {
    pub(crate) fn take_dropped_paths(&self, drop_id: &str) -> Vec<PathBuf> {
        let mut latest = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
        if latest.0.to_string() != drop_id {
            return Vec::new();
        }
        std::mem::take(&mut latest.1)
    }

    fn replace_dropped_paths(&self, paths: &[PathBuf]) -> String {
        let mut latest = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
        *latest = (latest.0 + 1, paths.to_vec());
        latest.0.to_string()
    }
}

pub(crate) fn hand_dropped_files_to_webview<R: Runtime>(window: &Window<R>, event: &DragDropEvent) {
    let DragDropEvent::Drop { paths, position } = event else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    let scale = crate::native::drop_position_scale(window);
    let drop_id = window.state::<DroppedFiles>().replace_dropped_paths(paths);
    if window
        .emit_to(
            EventTarget::labeled(window.label()),
            FILES_DROPPED_EVENT,
            DesktopFilesDroppedPayload {
                drop_id: drop_id.clone(),
                x: position.x / scale,
                y: position.y / scale,
            },
        )
        .is_err()
    {
        window.state::<DroppedFiles>().take_dropped_paths(&drop_id);
    }
}
