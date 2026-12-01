use std::path::{Component, Path, PathBuf};

use super::FilesRuntimeError;

pub(super) fn normalize_extension(extension_hint: Option<&str>) -> String {
    extension_hint
        .map(|value| value.trim().trim_start_matches('.'))
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 16
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
        .unwrap_or("bin")
        .to_ascii_lowercase()
}

pub(super) fn file_stem(identifier: &str, extension: &str) -> String {
    format!("{identifier}.{extension}")
}

pub(super) fn resolve_relative_path_under_root(
    root: &Path,
    relative_path: &str,
) -> Result<PathBuf, FilesRuntimeError> {
    let mut resolved = root.to_path_buf();
    for component in Path::new(relative_path).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(segment) => resolved.push(segment),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(FilesRuntimeError::PathEscape);
            }
        }
    }
    if !resolved.starts_with(root) {
        return Err(FilesRuntimeError::PathEscape);
    }
    Ok(resolved)
}

pub fn unique_session_suffix() -> String {
    facets_crypto::file_session_suffix()
}
