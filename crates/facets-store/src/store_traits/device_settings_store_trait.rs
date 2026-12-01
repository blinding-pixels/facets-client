use crate::{DeviceSettings, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait DeviceSettingsStore: Send {
    fn device_settings(&mut self) -> Result<DeviceSettings, StoreError>;

    fn save_device_settings(&mut self, settings: DeviceSettings) -> Result<(), StoreError>;
}
}
