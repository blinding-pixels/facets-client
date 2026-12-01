use crate::{
    delete_file_materialization_journal_attempt_from_connection,
    delete_file_materialization_journal_from_connection, delete_file_metadata_from_connection,
    list_file_materialization_journals_from_connection, list_file_metadata_from_connection,
    load_file_materialization_journal_from_connection, load_file_metadata_from_connection,
    upsert_file_materialization_journal_to_connection, upsert_file_metadata_to_connection,
    FilesMaterializationStore, NewFileMaterializationJournal, NewFileMetadata, StoreError,
    StoredFileMaterializationJournal, StoredFileMetadata,
};

use super::SqlcipherLocalUpdateStore;

impl FilesMaterializationStore for SqlcipherLocalUpdateStore {
    fn upsert_file_metadata(
        &mut self,
        metadata: NewFileMetadata,
    ) -> Result<StoredFileMetadata, StoreError> {
        measure_store_call!();
        upsert_file_metadata_to_connection(&mut self.connection, metadata)
    }

    fn load_file_metadata(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMetadata>, StoreError> {
        measure_store_call!();
        load_file_metadata_from_connection(&self.connection, file_id)
    }

    fn list_file_metadata(&mut self) -> Result<Vec<StoredFileMetadata>, StoreError> {
        measure_store_call!();
        list_file_metadata_from_connection(&self.connection)
    }

    fn delete_file_metadata(&mut self, file_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        delete_file_metadata_from_connection(&mut self.connection, file_id)
    }

    fn upsert_file_materialization_journal(
        &mut self,
        journal: NewFileMaterializationJournal,
    ) -> Result<StoredFileMaterializationJournal, StoreError> {
        measure_store_call!();
        upsert_file_materialization_journal_to_connection(&mut self.connection, journal)
    }

    fn load_file_materialization_journal(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMaterializationJournal>, StoreError> {
        measure_store_call!();
        load_file_materialization_journal_from_connection(&self.connection, file_id)
    }

    fn list_file_materialization_journals(
        &mut self,
    ) -> Result<Vec<StoredFileMaterializationJournal>, StoreError> {
        measure_store_call!();
        list_file_materialization_journals_from_connection(&self.connection)
    }

    fn delete_file_materialization_journal(&mut self, file_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        delete_file_materialization_journal_from_connection(&mut self.connection, file_id)
    }

    fn delete_file_materialization_journal_attempt(
        &mut self,
        file_id: &str,
        attempt_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        delete_file_materialization_journal_attempt_from_connection(
            &mut self.connection,
            file_id,
            attempt_id,
        )
    }
}
