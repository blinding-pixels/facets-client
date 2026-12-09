use facets_runtime::TaskFailure;

#[derive(Debug, Clone, Copy, PartialEq, Eq, specta::Type)]
pub(crate) struct DesktopCommandError(#[specta(type = ())] pub(crate) TaskFailure);

impl DesktopCommandError {
    pub(crate) fn host_refresh_public_reason(self) -> &'static str {
        match self.0 {
            TaskFailure::Panicked
            | TaskFailure::Cancelled
            | TaskFailure::Failed
            | TaskFailure::JoinUnavailable => "desktop-runtime-refresh-unavailable",
        }
    }
    pub(crate) fn tauri_error_cause(
        error: &tauri::Error,
    ) -> facets_runtime::RuntimeDiagnosticErrorClass {
        use facets_runtime::RuntimeDiagnosticErrorClass as Class;
        match error {
            tauri::Error::Runtime(_) => Class::DESKTOP_TAURI_RUNTIME,
            tauri::Error::WindowLabelAlreadyExists(_) => {
                Class::DESKTOP_TAURI_WINDOW_LABEL_ALREADY_EXISTS
            }
            tauri::Error::WebviewLabelAlreadyExists(_) => {
                Class::DESKTOP_TAURI_WEBVIEW_LABEL_ALREADY_EXISTS
            }
            tauri::Error::AssetNotFound(_) => Class::DESKTOP_TAURI_ASSET_NOT_FOUND,
            tauri::Error::Setup(_) => Class::DESKTOP_TAURI_SETUP,
            tauri::Error::PluginInitialization(..) => Class::DESKTOP_TAURI_PLUGIN_INITIALIZATION,
            tauri::Error::InvalidUrl(_) => Class::DESKTOP_TAURI_INVALID_URL,
            tauri::Error::InvalidWebviewUrl(_) => Class::DESKTOP_TAURI_INVALID_WEBVIEW_URL,
            tauri::Error::GlobPattern(_) => Class::DESKTOP_TAURI_GLOB_PATTERN,
            tauri::Error::Menu(_) => Class::DESKTOP_TAURI_MENU,
            tauri::Error::BadMenuIcon(_) => Class::DESKTOP_TAURI_BAD_MENU_ICON,
            tauri::Error::BadResourceId(_) => Class::DESKTOP_TAURI_BAD_RESOURCE_ID,
            tauri::Error::Anyhow(_) => Class::DESKTOP_TAURI_ANYHOW,
            tauri::Error::CannotDeserializeScope(_) => {
                Class::DESKTOP_TAURI_CANNOT_DESERIALIZE_SCOPE
            }
            tauri::Error::RawHandleError(_) => Class::DESKTOP_TAURI_RAW_HANDLE_ERROR,
            tauri::Error::Csprng(_) => Class::DESKTOP_TAURI_CSPRNG,
            tauri::Error::IllegalEventName(_) => Class::DESKTOP_TAURI_ILLEGAL_EVENT_NAME,
            tauri::Error::CannotReparentWebviewWindow => {
                Class::DESKTOP_TAURI_CANNOT_REPARENT_WEBVIEW_WINDOW
            }
            tauri::Error::InvalidWindowHandle => Class::DESKTOP_TAURI_INVALID_WINDOW_HANDLE,
            tauri::Error::FailedToReceiveMessage => Class::DESKTOP_TAURI_FAILED_TO_RECEIVE_MESSAGE,
            tauri::Error::NoParent => Class::DESKTOP_TAURI_NO_PARENT,
            tauri::Error::NoExtension => Class::DESKTOP_TAURI_NO_EXTENSION,
            tauri::Error::NoBasename => Class::DESKTOP_TAURI_NO_BASENAME,
            tauri::Error::UnknownPath => Class::DESKTOP_TAURI_UNKNOWN_PATH,
            tauri::Error::WindowNotFound => Class::DESKTOP_TAURI_WINDOW_NOT_FOUND,
            tauri::Error::WebviewNotFound => Class::DESKTOP_TAURI_WEBVIEW_NOT_FOUND,
            tauri::Error::UnstableFeatureNotSupported => {
                Class::DESKTOP_TAURI_UNSTABLE_FEATURE_NOT_SUPPORTED
            }
            tauri::Error::InvokeKey => Class::DESKTOP_TAURI_INVOKE_KEY,
            tauri::Error::Io(error) => {
                facets_runtime::IoFailureSite::DesktopTauriIo.class(error.kind())
            }
            tauri::Error::InvalidIcon(error) => {
                facets_runtime::IoFailureSite::DesktopTauriIconIo.class(error.kind())
            }
            tauri::Error::CurrentDir(error) => {
                facets_runtime::IoFailureSite::DesktopTauriCurrentDirIo.class(error.kind())
            }
            tauri::Error::Json(error) => Self::json_error_cause(error),
            tauri::Error::InvalidArgs(_, _, error) => {
                facets_runtime::JsonFailureSite::DesktopTauriInvalidArgs.class(error.classify())
            }
            tauri::Error::JoinError(error) => Self::join_error_cause(error),
            _ => Class::DESKTOP_TAURI_UNKNOWN_VARIANT,
        }
    }

    pub(crate) fn json_error_cause(
        error: &serde_json::Error,
    ) -> facets_runtime::RuntimeDiagnosticErrorClass {
        facets_runtime::JsonFailureSite::DesktopTauriJson.class(error.classify())
    }

    fn join_error_cause(
        error: &tokio::task::JoinError,
    ) -> facets_runtime::RuntimeDiagnosticErrorClass {
        Self::from_join_error(error).class(facets_runtime::TaskFailureSite::DesktopTauriTask)
    }

    pub(crate) fn record_tauri_failure(
        runtime: &facets_runtime::FacetsRuntime,
        step: facets_runtime::RuntimeDiagnosticErrorClass,
        error: &tauri::Error,
    ) {
        Self::record_cause(runtime, step, Self::tauri_error_cause(error));
    }

    pub(crate) fn record_join_failure(
        runtime: &facets_runtime::FacetsRuntime,
        step: facets_runtime::RuntimeDiagnosticErrorClass,
        error: &tokio::task::JoinError,
    ) {
        Self::record_cause(runtime, step, Self::join_error_cause(error));
    }

    fn record_cause(
        runtime: &facets_runtime::FacetsRuntime,
        step: facets_runtime::RuntimeDiagnosticErrorClass,
        cause: facets_runtime::RuntimeDiagnosticErrorClass,
    ) {
        let recorder = runtime.runtime_diagnostics_recorder();
        recorder.record_runtime_local_failure(
            step.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            step,
            false,
        );
        recorder.record_runtime_local_failure(
            step.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            cause,
            false,
        );
    }

    pub(crate) fn class(
        self,
        site: facets_runtime::TaskFailureSite,
    ) -> facets_runtime::RuntimeDiagnosticErrorClass {
        site.class(self.0)
    }

    pub(crate) fn host_refresh_diagnostic_class(
        self,
    ) -> facets_runtime::RuntimeDiagnosticErrorClass {
        self.class(facets_runtime::TaskFailureSite::DesktopHostRefreshTask)
    }

    pub(crate) fn from_join_error(error: &tokio::task::JoinError) -> Self {
        Self(if error.is_panic() {
            TaskFailure::Panicked
        } else if error.is_cancelled() {
            TaskFailure::Cancelled
        } else {
            TaskFailure::JoinUnavailable
        })
    }

    pub(crate) fn backup_cloud_query_diagnostic_reason(self) -> &'static str {
        match self.0 {
            TaskFailure::Panicked => "backup-cloud-query-worker.panicked",
            TaskFailure::Cancelled => "backup-cloud-query-worker.cancelled",
            TaskFailure::JoinUnavailable => "backup-cloud-query-worker.unavailable",
            TaskFailure::Failed => "backup-cloud-query-worker.tauri-unavailable",
        }
    }

    pub(crate) fn backup_cloud_create_diagnostic_reason(self) -> &'static str {
        match self.0 {
            TaskFailure::Panicked => "backup-cloud-create-worker.panicked",
            TaskFailure::Cancelled => "backup-cloud-create-worker.cancelled",
            TaskFailure::JoinUnavailable => "backup-cloud-create-worker.unavailable",
            TaskFailure::Failed => "backup-cloud-create-worker.tauri-unavailable",
        }
    }

    pub(crate) fn backup_cloud_restore_diagnostic_reason(self) -> &'static str {
        match self.0 {
            TaskFailure::Panicked => "backup-cloud-restore-worker.panicked",
            TaskFailure::Cancelled => "backup-cloud-restore-worker.cancelled",
            TaskFailure::JoinUnavailable => "backup-cloud-restore-worker.unavailable",
            TaskFailure::Failed => "backup-cloud-restore-worker.tauri-unavailable",
        }
    }

    pub(crate) fn native_recovery_phrase_diagnostic_reason(self) -> &'static str {
        match self.0 {
            TaskFailure::Panicked => "native-recovery-phrase-worker-panicked",
            TaskFailure::Cancelled => "native-recovery-phrase-worker-cancelled",
            TaskFailure::JoinUnavailable => "native-recovery-phrase-worker-unavailable",
            TaskFailure::Failed => "native-recovery-phrase-tauri-unavailable",
        }
    }
}

impl serde::Serialize for DesktopCommandError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_unit()
    }
}

#[cfg(test)]
mod tests {
    use super::{DesktopCommandError, TaskFailure};

    #[test]
    fn every_desktop_command_error_reaches_the_webview_as_null() {
        for error in [
            TaskFailure::Panicked,
            TaskFailure::Cancelled,
            TaskFailure::Failed,
            TaskFailure::JoinUnavailable,
        ] {
            assert_eq!(
                serde_json::to_value(DesktopCommandError(error))
                    .expect("the command error should serialize"),
                serde_json::Value::Null
            );
        }
    }
}
