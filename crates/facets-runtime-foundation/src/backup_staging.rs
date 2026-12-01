use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupStagingCleanupError(crate::RuntimeDiagnosticErrorClass);

impl BackupStagingCleanupError {
    pub fn diagnostic_reason(self) -> &'static str {
        self.0.as_str()
    }
}

pub fn cleanup_private_artifact(
    path: &Path,
    directory: &Path,
) -> Result<(), BackupStagingCleanupError> {
    cleanup_private_artifacts(std::iter::once(path), directory)
}

pub fn cleanup_private_artifacts<'a>(
    paths: impl IntoIterator<Item = &'a Path>,
    directory: &Path,
) -> Result<(), BackupStagingCleanupError> {
    let file = paths
        .into_iter()
        .filter_map(|path| remove_path(path, |path| std::fs::remove_file(path)))
        .fold(None, |first, kind| first.or(Some(kind)))
        .map(|kind| crate::IoFailureSite::BackupStagingCleanupFile.class(kind));
    let directory = remove_path(directory, |path| std::fs::remove_dir(path))
        .map(|kind| crate::IoFailureSite::BackupStagingCleanupDirectory.class(kind));
    file.or(directory)
        .map_or(Ok(()), |cause| Err(BackupStagingCleanupError(cause)))
}

fn remove_path(
    path: &Path,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Option<std::io::ErrorKind> {
    match remove(path) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(error.kind()),
    }
}
