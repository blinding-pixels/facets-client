use facets_store::DeviceSettings;

use crate::{FacetsRuntime, RuntimeStoreAccessError};

impl FacetsRuntime {
    pub fn device_settings(&self) -> Result<DeviceSettings, RuntimeStoreAccessError> {
        match self.in_open_local_store(|store| store.device_settings()) {
            Err(RuntimeStoreAccessError::LocalStoreNotOpen { .. }) => Ok(DeviceSettings::default()),
            read => read,
        }
    }

    pub fn save_device_settings(
        &self,
        settings: DeviceSettings,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.in_open_local_store(|store| store.save_device_settings(settings))
    }
}
