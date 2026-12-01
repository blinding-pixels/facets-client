use rusqlite::{params, Connection, OptionalExtension};

use crate::{to_i64, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceDirectoryPublication {
    pub published_local_entries: String,
}

pub(crate) fn load_space_directory_publication_from_connection(
    connection: &Connection,
    account_id: &str,
) -> Result<Option<StoredSpaceDirectoryPublication>, StoreError> {
    connection
        .query_row(
            "SELECT published_local_entries
             FROM space_directory_publications WHERE account_id = ?1",
            params![account_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map(|entries| {
            entries.map(|published_local_entries| StoredSpaceDirectoryPublication {
                published_local_entries,
            })
        })
        .map_err(StoreError::from)
}

pub(crate) fn save_space_directory_publication_to_connection(
    connection: &Connection,
    account_id: &str,
    published_local_entries: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    if account_id.trim().is_empty() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    connection.execute(
        "INSERT INTO space_directory_publications
           (account_id, published_local_entries, updated_at_unix_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(account_id) DO UPDATE SET
           published_local_entries = excluded.published_local_entries,
           updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![account_id, published_local_entries, to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceDirectoryPublicationSqlSaveSpaceDirectoryPublicationToConnectionWriteNowUnixMs)?],
    )?;
    Ok(())
}
