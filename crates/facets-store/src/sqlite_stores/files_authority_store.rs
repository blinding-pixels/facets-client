use crate::{
    delete_file_access_session_from_connection, delete_file_restore_record_from_connection,
    list_file_access_sessions_from_connection, list_file_authority_records_from_connection,
    list_file_restore_records_from_connection, load_file_access_session_from_connection,
    load_file_authority_record_from_connection, load_file_restore_record_from_connection,
    rebind_file_authority_record_after_backup_recovery_to_connection,
    update_file_authority_record_if_current_to_connection,
    upsert_file_access_session_to_connection, upsert_file_authority_record_to_connection,
    upsert_file_restore_record_to_connection, FileAuthorityState, FilesAuthorityStore,
    NewFileAccessSession, NewFileAuthorityRecord, NewFileRestoreRecord, StoreError,
    StoredFileAccessSession, StoredFileAuthorityRecord, StoredFileRestoreRecord,
};

use super::SqlcipherLocalUpdateStore;

impl FilesAuthorityStore for SqlcipherLocalUpdateStore {
    fn upsert_file_authority_record(
        &mut self,
        record: NewFileAuthorityRecord,
    ) -> Result<StoredFileAuthorityRecord, StoreError> {
        measure_store_call!();
        upsert_file_authority_record_to_connection(&mut self.connection, record)
    }

    fn update_file_authority_record_if_current(
        &mut self,
        record: NewFileAuthorityRecord,
        expected_state: FileAuthorityState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
        measure_store_call!();
        update_file_authority_record_if_current_to_connection(
            &mut self.connection,
            record,
            expected_state,
            expected_updated_at_unix_ms,
        )
    }

    fn rebind_file_authority_record_after_backup_recovery(
        &mut self,
        expected: &StoredFileAuthorityRecord,
        replacement_device_binding_id: &str,
        recovery_epoch: u64,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
        measure_store_call!();
        rebind_file_authority_record_after_backup_recovery_to_connection(
            &mut self.connection,
            expected,
            replacement_device_binding_id,
            recovery_epoch,
        )
    }

    fn load_file_authority_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_file_authority_record_from_connection(&self.connection, file_id)
    }

    fn list_file_authority_records(
        &mut self,
    ) -> Result<Vec<StoredFileAuthorityRecord>, StoreError> {
        measure_store_call!();
        list_file_authority_records_from_connection(&self.connection)
    }

    fn upsert_file_access_session(
        &mut self,
        session: NewFileAccessSession,
    ) -> Result<StoredFileAccessSession, StoreError> {
        measure_store_call!();
        upsert_file_access_session_to_connection(&mut self.connection, session)
    }

    fn load_file_access_session(
        &mut self,
        session_id: &str,
    ) -> Result<Option<StoredFileAccessSession>, StoreError> {
        measure_store_call!();
        load_file_access_session_from_connection(&self.connection, session_id)
    }

    fn list_file_access_sessions(&mut self) -> Result<Vec<StoredFileAccessSession>, StoreError> {
        measure_store_call!();
        list_file_access_sessions_from_connection(&self.connection)
    }

    fn delete_file_access_session(&mut self, session_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        delete_file_access_session_from_connection(&mut self.connection, session_id)
    }

    fn upsert_file_restore_record(
        &mut self,
        record: NewFileRestoreRecord,
    ) -> Result<StoredFileRestoreRecord, StoreError> {
        measure_store_call!();
        upsert_file_restore_record_to_connection(&mut self.connection, record)
    }

    fn load_file_restore_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileRestoreRecord>, StoreError> {
        measure_store_call!();
        load_file_restore_record_from_connection(&self.connection, file_id)
    }

    fn list_file_restore_records(&mut self) -> Result<Vec<StoredFileRestoreRecord>, StoreError> {
        measure_store_call!();
        list_file_restore_records_from_connection(&self.connection)
    }

    fn delete_file_restore_record(&mut self, file_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        delete_file_restore_record_from_connection(&mut self.connection, file_id)
    }
}
