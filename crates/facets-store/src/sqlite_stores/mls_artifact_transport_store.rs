use crate::{
    count_published_key_package_states_from_connection,
    list_published_unconsumed_key_package_states_from_connection,
    load_openmls_key_package_state_from_connection,
    mark_key_package_state_relay_consumed_in_connection,
    mark_openmls_key_package_state_used_for_joiner_welcome_in_connection,
    mark_openmls_key_package_state_used_in_connection,
    mark_published_key_package_states_unpublished_in_connection,
    record_published_key_package_states_in_connection,
    save_openmls_key_package_state_to_connection, NewOpenMlsKeyPackageState, StoreError,
    StoredOpenMlsKeyPackageState, SyncMlsArtifactTransportStore,
};

use super::SqlcipherLocalUpdateStore;

impl SyncMlsArtifactTransportStore for SqlcipherLocalUpdateStore {
    fn save_openmls_key_package_state(
        &mut self,
        state: NewOpenMlsKeyPackageState,
    ) -> Result<StoredOpenMlsKeyPackageState, StoreError> {
        measure_store_call!();
        save_openmls_key_package_state_to_connection(&self.connection, state)
    }

    fn load_openmls_key_package_state(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<Option<StoredOpenMlsKeyPackageState>, StoreError> {
        measure_store_call!();
        load_openmls_key_package_state_from_connection(&self.connection, key_package_sha256)
    }

    fn mark_openmls_key_package_state_used(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_openmls_key_package_state_used_in_connection(&self.connection, key_package_sha256)
    }

    fn mark_openmls_key_package_state_used_for_joiner_welcome(
        &mut self,
        key_package_sha256: &str,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
        keying: crate::NewSyncKeyingEpoch,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_openmls_key_package_state_used_for_joiner_welcome_in_connection(
            &mut self.connection,
            key_package_sha256,
            space_id,
            participant_id,
            keying,
        )
    }

    fn record_published_key_package_states(
        &mut self,
        states: Vec<NewOpenMlsKeyPackageState>,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
        measure_store_call!();
        record_published_key_package_states_in_connection(&mut self.connection, states)
    }

    fn mark_published_key_package_states_unpublished(
        &mut self,
        key_package_sha256s: &[String],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_published_key_package_states_unpublished_in_connection(
            &mut self.connection,
            key_package_sha256s,
        )
    }

    fn list_last_resort_key_package_states(
        &mut self,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
        measure_store_call!();
        crate::list_last_resort_key_package_states_from_connection(&self.connection)
    }

    fn delete_last_resort_key_package_states_not_held(
        &mut self,
        account_subject: &str,
        device_id: &str,
        held_key_package_sha256s: &[String],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::delete_last_resort_key_package_states_not_held_in_connection(
            &mut self.connection,
            account_subject,
            device_id,
            held_key_package_sha256s,
        )
    }

    fn mark_key_package_state_relay_consumed(
        &mut self,
        key_package_sha256: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_key_package_state_relay_consumed_in_connection(&self.connection, key_package_sha256)
    }

    fn list_published_unconsumed_key_package_states(
        &mut self,
        account_subject: &str,
        device_id: &str,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
        measure_store_call!();
        list_published_unconsumed_key_package_states_from_connection(
            &self.connection,
            account_subject,
            device_id,
        )
    }

    fn count_published_key_package_states(
        &mut self,
        account_subject: &str,
        device_id: &str,
    ) -> Result<u32, StoreError> {
        measure_store_call!();
        count_published_key_package_states_from_connection(
            &self.connection,
            account_subject,
            device_id,
        )
    }
}
