use facets_runtime::{FacetsRuntime, RuntimeDiagnosticErrorClass as Class};
use std::path::PathBuf;
use std::sync::Arc;

#[path = "platform_unlock/desktop_platform_unlock_config.rs"]
mod config;
#[path = "native/platform_unlock_key.rs"]
mod native;
#[path = "platform_unlock/desktop_unlock_orchestrator.rs"]
mod orchestrator;

pub(crate) use config::*;
use native::*;
pub(crate) use orchestrator::*;

pub(crate) fn desktop_runtime_and_orchestrator_for_app(
    resource_dir: Option<PathBuf>,
    app_data_dir: Option<PathBuf>,
) -> (FacetsRuntime, DesktopUnlockOrchestrator) {
    let bootstrap_context = DesktopRuntimeBootstrapContext::new(resource_dir, app_data_dir);
    let store_config = match DesktopLocalStoreBootstrapConfig::from_lookup_or_packaged(
        |key| match std::env::var(key) {
            Ok(value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            Err(std::env::VarError::NotUnicode(_value)) => {
                Class::DESKTOP_BOOTSTRAP_ENV_NOT_UNICODE.write_diagnostic_to_stderr();
                None
            }
        },
        &bootstrap_context,
    ) {
        Ok(store_config) => store_config,
        Err(DesktopLocalStoreBootstrapConfigError::MissingEnvVars(missing_env_vars)) => {
            match (
                missing_env_vars.contains(&"FACETS_LOCAL_STORE_PATH"),
                missing_env_vars.contains(&"FACETS_VAULT_BOOTSTRAP_STORE_PATH"),
            ) {
                (true, true) => Class::BOOTSTRAP_BOTH_STORE_PATHS_MISSING,
                (true, false) => Class::BOOTSTRAP_MAIN_STORE_PATH_MISSING,
                (false, true) => Class::BOOTSTRAP_VAULT_STORE_PATH_MISSING,
                (false, false) => Class::BOOTSTRAP_CONFIG_REQUIRED_PATH_UNKNOWN,
            }
            .write_diagnostic_to_stderr();
            return (
                FacetsRuntime::unavailable_at_startup("local-store-config-missing"),
                DesktopUnlockOrchestrator::default(),
            );
        }
        Err(DesktopLocalStoreBootstrapConfigError::MissingAppDataDir) => {
            Class::BOOTSTRAP_APP_DATA_DIR_MISSING.write_diagnostic_to_stderr();
            return (
                FacetsRuntime::unavailable_at_startup("local-store-app-data-unavailable"),
                DesktopUnlockOrchestrator::default(),
            );
        }
    };

    if !store_config.path.is_absolute() {
        Class::BOOTSTRAP_MAIN_STORE_PATH_RELATIVE.write_diagnostic_to_stderr();
        return (
            FacetsRuntime::unavailable_at_startup("local-store-path-invalid"),
            DesktopUnlockOrchestrator::default(),
        );
    }
    if !store_config.vault_bootstrap_store_path.is_absolute() {
        Class::BOOTSTRAP_VAULT_STORE_PATH_RELATIVE.write_diagnostic_to_stderr();
        return (
            FacetsRuntime::unavailable_at_startup("local-store-path-invalid"),
            DesktopUnlockOrchestrator::default(),
        );
    }

    let (runtime, core) = facets_host::UnlockOrchestrator::open_device_store(
        move || store_config.clone().persisted_runtime_bootstrap_config(),
        Arc::new(NativePlatformUnlockKey),
        |error| {
            if let Some(operation) = error.operation() {
                operation.write_diagnostic_to_stderr();
            }
            error.diagnostic_class().write_diagnostic_to_stderr();
        },
    );
    (runtime, DesktopUnlockOrchestrator { core })
}

#[cfg(test)]
#[path = "platform_unlock/tests.rs"]
mod tests;
