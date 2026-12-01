#[path = "shell/dropped_files.rs"]
mod dropped_files;
#[path = "shell/file_embed_scheme.rs"]
pub(crate) mod file_embed_scheme;
#[path = "shell/menu.rs"]
mod menu;
#[path = "shell/runtime_refresh.rs"]
mod runtime_refresh;
#[path = "shell/window_routing.rs"]
mod window_routing;
#[path = "shell/window_save_flush.rs"]
mod window_save_flush;

pub(crate) use dropped_files::*;
pub(crate) use file_embed_scheme::register_file_embed_scheme;
pub(crate) use menu::*;
pub(crate) use runtime_refresh::*;
pub(crate) use window_routing::*;
pub(crate) use window_save_flush::*;
