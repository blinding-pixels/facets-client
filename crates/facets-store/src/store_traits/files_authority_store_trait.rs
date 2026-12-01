use crate::StoreError;
use crate::{
    FileAuthorityState, NewFileAccessSession, NewFileAuthorityRecord, NewFileRestoreRecord,
    StoredFileAccessSession, StoredFileAuthorityRecord, StoredFileRestoreRecord,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait FilesAuthorityStore: Send {
    fn upsert_file_authority_record(
        &mut self,
        record: NewFileAuthorityRecord,
    ) -> Result<StoredFileAuthorityRecord, StoreError>;

    fn update_file_authority_record_if_current(
        &mut self,
        record: NewFileAuthorityRecord,
        expected_state: FileAuthorityState,
        expected_updated_at_unix_ms: u64,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError>;

    fn rebind_file_authority_record_after_backup_recovery(
        &mut self,
        expected: &StoredFileAuthorityRecord,
        replacement_device_binding_id: &str,
        recovery_epoch: u64,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError>;

    fn load_file_authority_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileAuthorityRecord>, StoreError>;

    fn list_file_authority_records(&mut self)
        -> Result<Vec<StoredFileAuthorityRecord>, StoreError>;

    fn upsert_file_access_session(
        &mut self,
        session: NewFileAccessSession,
    ) -> Result<StoredFileAccessSession, StoreError>;

    fn load_file_access_session(
        &mut self,
        session_id: &str,
    ) -> Result<Option<StoredFileAccessSession>, StoreError>;

    fn list_file_access_sessions(&mut self) -> Result<Vec<StoredFileAccessSession>, StoreError>;

    fn delete_file_access_session(&mut self, session_id: &str) -> Result<(), StoreError>;

    fn upsert_file_restore_record(
        &mut self,
        record: NewFileRestoreRecord,
    ) -> Result<StoredFileRestoreRecord, StoreError>;

    fn load_file_restore_record(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileRestoreRecord>, StoreError>;

    fn list_file_restore_records(&mut self) -> Result<Vec<StoredFileRestoreRecord>, StoreError>;

    fn delete_file_restore_record(&mut self, file_id: &str) -> Result<(), StoreError>;
}
}
