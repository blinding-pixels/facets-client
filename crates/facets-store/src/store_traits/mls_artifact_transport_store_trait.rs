use crate::StoreError;
use crate::{NewOpenMlsKeyPackageState, StoredOpenMlsKeyPackageState};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SyncMlsArtifactTransportStore: Send {
    fn save_openmls_key_package_state(
        &mut self,
        state: NewOpenMlsKeyPackageState,
    ) -> Result<StoredOpenMlsKeyPackageState, StoreError>;

    fn load_openmls_key_package_state(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<Option<StoredOpenMlsKeyPackageState>, StoreError>;

    fn mark_openmls_key_package_state_used(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<(), StoreError>;

    fn mark_openmls_key_package_state_used_for_joiner_welcome(
        &mut self,
        key_package_sha256: &str,
        space_id: & facets_sync :: SpaceId,
        participant_id: &str,
        keying: crate::NewSyncKeyingEpoch,
    ) -> Result<(), StoreError>;

    fn record_published_key_package_states(
        &mut self,
        states: Vec<NewOpenMlsKeyPackageState>,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError>;

    fn mark_published_key_package_states_unpublished(
        &mut self,
        key_package_sha256s: &[String],
    ) -> Result<(), StoreError>;

    fn list_last_resort_key_package_states(
        &mut self,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError>;

    fn delete_last_resort_key_package_states_not_held(
        &mut self,
        account_subject: &str,
        device_id: &str,
        held_key_package_sha256s: &[String],
    ) -> Result<(), StoreError>;

    fn mark_key_package_state_relay_consumed(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<(), StoreError>;

    fn list_published_unconsumed_key_package_states(
        &mut self,
        account_subject: &str,
        device_id: &str,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError>;

    fn count_published_key_package_states(
        &mut self,
        account_subject: &str,
        device_id: &str,
    ) -> Result<u32, StoreError>;
}
}
