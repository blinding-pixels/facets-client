use rusqlite::{params, Connection};

use super::upsert_file_manifest_tombstone_in_connection;
use crate::{
    from_i64, to_i64, validate_file_id, NewFileManifestTombstone, StoreError,
    StoredFileManifestTombstone,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLinkedFileDeletionNotice {
    pub tombstone_id: String,
    pub file_id: String,
    pub space_id: facets_sync::SpaceId,
    pub document_scope_id: facets_sync::ScopeId,
    pub document_stream_id: String,
    pub deleted_by_device_id: Option<String>,
    pub recorded_at_unix_ms: u64,
}

pub(crate) fn record_received_file_delete_to_connection(
    connection: &mut Connection,
    tombstone: NewFileManifestTombstone,
    file_id: &str,
    space_id: &facets_sync::SpaceId,
    deleted_by_device_id: Option<&str>,
) -> Result<StoredFileManifestTombstone, StoreError> {
    validate_file_id(file_id)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesLinkedFileDeletionNoticeSqlRecordReceivedFileDeleteToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    let stored =
        upsert_file_manifest_tombstone_in_connection(&transaction, &tombstone, now_unix_ms)?;
    for (document_scope_id, document_stream_id) in
        crate::sync::document_file_references::unacknowledged_document_edits_embedding_file_from_connection(
            &transaction,
            file_id,
        )?
    {
        transaction.execute(
            "INSERT OR IGNORE INTO file_linked_deletion_notices
               (tombstone_id, file_id, space_id, document_scope_id, document_stream_id,
                deleted_by_device_id, recorded_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                stored.tombstone_id,
                file_id,
                space_id.as_str(),
                document_scope_id.as_str(),
                document_stream_id,
                deleted_by_device_id,
                to_i64(now_unix_ms, crate::StoreNumericField::FilesLinkedFileDeletionNoticeSqlRecordReceivedFileDeleteToConnectionWriteNowUnixMs)?,
            ],
        )?;
    }
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn list_linked_file_deletion_notices_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredLinkedFileDeletionNotice>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT tombstone_id, file_id, space_id, document_scope_id, document_stream_id,
                deleted_by_device_id, recorded_at_unix_ms
         FROM file_linked_deletion_notices
         ORDER BY recorded_at_unix_ms, tombstone_id, document_scope_id, document_stream_id",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, i64>(6)?,
        ))
    })?;
    rows.map(|row| {
        let (
            tombstone_id,
            file_id,
            space_id,
            document_scope_id,
            document_stream_id,
            deleted_by_device_id,
            recorded_at_unix_ms,
        ) = row?;
        Ok(StoredLinkedFileDeletionNotice {
            tombstone_id,
            file_id,
            space_id: facets_sync::SpaceId::from(space_id),
            document_scope_id: facets_sync::ScopeId::from(document_scope_id),
            document_stream_id,
            deleted_by_device_id,
            recorded_at_unix_ms: from_i64(recorded_at_unix_ms, crate::StoreNumericField::FilesLinkedFileDeletionNoticeSqlListLinkedFileDeletionNoticesFromConnectionReadRecordedAtUnixMs)?,
        })
    })
    .collect()
}

pub(crate) fn clear_linked_file_deletion_notice_in_connection(
    connection: &Connection,
    notice: &StoredLinkedFileDeletionNotice,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM file_linked_deletion_notices
         WHERE tombstone_id = ?1 AND document_scope_id = ?2 AND document_stream_id = ?3",
        params![
            notice.tombstone_id,
            notice.document_scope_id.as_str(),
            notice.document_stream_id,
        ],
    )?;
    Ok(())
}
