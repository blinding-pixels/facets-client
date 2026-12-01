use crate::StoreError;
use crate::{
    NewFileMaterializationJournal, NewFileMetadata, StoredFileMaterializationJournal,
    StoredFileMetadata,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait FilesMaterializationStore: Send {
    fn upsert_file_metadata(
        &mut self,
        metadata: NewFileMetadata,
    ) -> Result<StoredFileMetadata, StoreError>;

    fn load_file_metadata(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMetadata>, StoreError>;

    fn list_file_metadata(&mut self) -> Result<Vec<StoredFileMetadata>, StoreError>;

    fn delete_file_metadata(&mut self, file_id: &str) -> Result<(), StoreError>;

    fn upsert_file_materialization_journal(
        &mut self,
        journal: NewFileMaterializationJournal,
    ) -> Result<StoredFileMaterializationJournal, StoreError>;

    fn load_file_materialization_journal(
        &mut self,
        file_id: &str,
    ) -> Result<Option<StoredFileMaterializationJournal>, StoreError>;

    fn list_file_materialization_journals(
        &mut self,
    ) -> Result<Vec<StoredFileMaterializationJournal>, StoreError>;

    fn delete_file_materialization_journal(&mut self, file_id: &str) -> Result<(), StoreError>;

    fn delete_file_materialization_journal_attempt(
        &mut self,
        file_id: &str,
        attempt_id: &str,
    ) -> Result<(), StoreError>;
}
}
