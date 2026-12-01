use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineMarkingError {
    Io(std::io::ErrorKind, crate::RuntimeDiagnosticErrorClass),
    Unsupported(crate::RuntimeDiagnosticErrorClass),
}

pub fn quarantine_marking_supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "ios"))
}

pub fn apply_quarantine_marker(path: &Path) -> Result<(), QuarantineMarkingError> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        xattr::set(
            path,
            "com.apple.quarantine",
            quarantine_marker_value().as_bytes(),
        )
        .map_err(|error| {
            map_quarantine_io_error(error, crate::IoFailureSite::FilesQuarantineApplyMarker)
        })?;
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    {
        let _: &Path = path;
        Err(QuarantineMarkingError::Unsupported(
            crate::RuntimeDiagnosticErrorClass::FILES_QUARANTINE_PLATFORM_UNSUPPORTED,
        ))
    }
}

#[cfg(all(
    any(test, feature = "test-support"),
    any(target_os = "macos", target_os = "ios")
))]
pub fn current_quarantine_marker(path: &Path) -> Result<Option<Vec<u8>>, QuarantineMarkingError> {
    xattr::get(path, "com.apple.quarantine").map_err(|error| {
        map_quarantine_io_error(error, crate::IoFailureSite::FilesQuarantineReadMarker)
    })
}

#[cfg(all(
    any(test, feature = "test-support"),
    not(any(target_os = "macos", target_os = "ios"))
))]
pub fn current_quarantine_marker(_path: &Path) -> Result<Option<Vec<u8>>, QuarantineMarkingError> {
    Ok(None)
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn quarantine_marker_value() -> String {
    "0081;00000000;Facets;preview-boundary".to_string()
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn map_quarantine_io_error(
    error: std::io::Error,
    site: crate::IoFailureSite,
) -> QuarantineMarkingError {
    let kind = error.kind();
    let diagnostic = site.class(kind);
    match kind {
        std::io::ErrorKind::Unsupported => QuarantineMarkingError::Unsupported(diagnostic),
        kind => QuarantineMarkingError::Io(kind, diagnostic),
    }
}

impl QuarantineMarkingError {
    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Io(_, diagnostic) | Self::Unsupported(diagnostic) => *diagnostic,
        }
    }
}
