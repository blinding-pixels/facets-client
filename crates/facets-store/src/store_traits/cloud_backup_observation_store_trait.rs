use crate::{CloudBackupObservation, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait CloudBackupObservationStore: Send {
    fn load_cloud_backup_observation(&mut self)
        -> Result<Option<CloudBackupObservation>, StoreError>;

    fn save_cloud_backup_observation(
        &mut self,
        observation: &CloudBackupObservation,
    ) -> Result<(), StoreError>;

    fn owe_cloud_backup_listing(
        &mut self,
        unless_checked_since_unix_ms: u64,
        restart_backoff: bool,
    ) -> Result<(), StoreError>;
}
}
