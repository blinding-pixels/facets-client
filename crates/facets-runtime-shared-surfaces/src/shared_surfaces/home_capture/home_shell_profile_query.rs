use crate::shared_surfaces::SharedSurfacesRuntimeHost;
use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError};
use facets_store::StoredLocalAccountBootstrapRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellProfileSnapshot {
    pub name: String,
    pub initials: String,
    pub menu_label: String,
}

fn shell_profile_from_local_account_record(
    record: StoredLocalAccountBootstrapRecord,
    profile: &facets_runtime_foundation::ProfileContents,
) -> Option<ShellProfileSnapshot> {
    let (first_name, last_name) =
        profile.shown_name((record.profile_first_name, record.profile_last_name));
    let first_name = trimmed_non_empty(first_name.as_deref());
    let last_name = trimmed_non_empty(last_name.as_deref());
    let name = [first_name, last_name]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    if name.is_empty() {
        return None;
    }

    Some(ShellProfileSnapshot {
        initials: shell_profile_initials(first_name, last_name),
        name,
        menu_label: "Menu".to_string(),
    })
}

fn trimmed_non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn shell_profile_initials(first_name: Option<&str>, last_name: Option<&str>) -> String {
    let initials = [first_name, last_name]
        .into_iter()
        .flatten()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect::<String>();

    if initials.is_empty() {
        "FU".to_string()
    } else {
        initials
    }
}

fn default_shell_profile() -> ShellProfileSnapshot {
    ShellProfileSnapshot {
        name: "Facets User".to_string(),
        initials: "FU".to_string(),
        menu_label: "Menu".to_string(),
    }
}

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub fn query_shell_profile(&self) -> Result<ShellProfileSnapshot, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let held = <facets_runtime_foundation::ProfileContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?;
        let profile = store
            .load_any_local_account_bootstrap_record()
            .map_err(RuntimeStoreAccessError::from)?
            .and_then(|record| shell_profile_from_local_account_record(record, &held))
            .unwrap_or_else(default_shell_profile);

        Ok(profile)
    }
}
