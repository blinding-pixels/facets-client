use super::PathBuf;
use facets_runtime::PersistedRuntimeBootstrapConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DesktopLocalStoreBootstrapConfig {
    pub(super) path: PathBuf,
    pub(super) vault_bootstrap_store_path: PathBuf,
}

impl DesktopLocalStoreBootstrapConfig {
    pub(super) fn persisted_runtime_bootstrap_config(self) -> PersistedRuntimeBootstrapConfig {
        PersistedRuntimeBootstrapConfig::on_device(self.path, self.vault_bootstrap_store_path)
    }

    pub(super) fn from_lookup_or_packaged(
        lookup: impl FnMut(&str) -> Option<String>,
        bootstrap_context: &DesktopRuntimeBootstrapContext,
    ) -> Result<Self, DesktopLocalStoreBootstrapConfigError> {
        Self::from_lookup_or_packaged_with_policy(
            lookup,
            bootstrap_context,
            desktop_env_overrides_allowed(),
        )
    }

    pub(super) fn from_lookup_or_packaged_with_policy(
        mut lookup: impl FnMut(&str) -> Option<String>,
        bootstrap_context: &DesktopRuntimeBootstrapContext,
        allow_env_overrides: bool,
    ) -> Result<Self, DesktopLocalStoreBootstrapConfigError> {
        if !allow_env_overrides {
            return Self::from_packaged(bootstrap_context);
        }
        if lookup("FACETS_LOCAL_STORE_PATH").is_none()
            && lookup("FACETS_VAULT_BOOTSTRAP_STORE_PATH").is_none()
        {
            return Self::from_packaged(bootstrap_context);
        }
        Self::from_lookup(lookup)
    }

    pub(super) fn from_lookup(
        mut lookup: impl FnMut(&str) -> Option<String>,
    ) -> Result<Self, DesktopLocalStoreBootstrapConfigError> {
        let mut missing_env_vars = Vec::new();
        let mut required_path = |name: &'static str| {
            lookup(name).map(PathBuf::from).unwrap_or_else(|| {
                missing_env_vars.push(name);
                PathBuf::new()
            })
        };
        let path = required_path("FACETS_LOCAL_STORE_PATH");
        let vault_bootstrap_store_path = required_path("FACETS_VAULT_BOOTSTRAP_STORE_PATH");
        if !missing_env_vars.is_empty() {
            return Err(DesktopLocalStoreBootstrapConfigError::MissingEnvVars(
                missing_env_vars,
            ));
        }
        Ok(Self {
            path,
            vault_bootstrap_store_path,
        })
    }

    fn from_packaged(
        bootstrap_context: &DesktopRuntimeBootstrapContext,
    ) -> Result<Self, DesktopLocalStoreBootstrapConfigError> {
        let (path, vault_bootstrap_store_path) = facets_runtime::device_vault_store_paths(
            bootstrap_context
                .app_data_dir
                .as_ref()
                .ok_or(DesktopLocalStoreBootstrapConfigError::MissingAppDataDir)?,
        );
        Ok(Self {
            path,
            vault_bootstrap_store_path,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DesktopRuntimeBootstrapContext {
    resource_dir: Option<PathBuf>,
    app_data_dir: Option<PathBuf>,
}

impl DesktopRuntimeBootstrapContext {
    pub(super) fn new(resource_dir: Option<PathBuf>, app_data_dir: Option<PathBuf>) -> Self {
        Self {
            resource_dir,
            app_data_dir,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DesktopLocalStoreBootstrapConfigError {
    MissingEnvVars(Vec<&'static str>),
    MissingAppDataDir,
}

pub(super) fn desktop_env_overrides_allowed() -> bool {
    cfg!(debug_assertions)
}
