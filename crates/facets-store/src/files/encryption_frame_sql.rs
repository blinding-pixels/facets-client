use rusqlite::{params, Connection};

use crate::{
    from_i64, to_i64, validate_file_encryption_frame, validate_file_id, validate_revision_id,
    validate_stored_file_encryption_frame, FileRevisionRendition, NewFileEncryptionFrame,
    StoreError, StoredFileEncryptionFrame,
};
use facets_sync::relay::transport::object_broker::{
    file_encryption_record_layout, FULL_FILE_ENCRYPTION_RECORD_BYTES,
};

const MAX_FILE_CIPHERTEXT_RANGE_BYTES: u64 = 8 * 1024 * 1024;

pub(crate) fn remove_file_encryption_frames_in_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    connection.execute(
        "DELETE FROM file_encryption_frames WHERE file_id = ?1",
        params![file_id],
    )?;
    Ok(())
}

pub(crate) fn replace_file_encryption_frames_to_connection(
    connection: &mut Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
    rows: Vec<NewFileEncryptionFrame>,
) -> Result<Vec<StoredFileEncryptionFrame>, StoreError> {
    let transaction = connection.transaction()?;
    let stored = replace_file_encryption_frames_in_connection(
        &transaction,
        file_id,
        revision_id,
        rendition,
        rows,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesEncryptionFrameSqlReplaceFileEncryptionFramesToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn replace_file_encryption_frames_in_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
    rows: Vec<NewFileEncryptionFrame>,
    now_unix_ms: u64,
) -> Result<Vec<StoredFileEncryptionFrame>, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    let mut layout =
        RenditionFrameLayout::for_manifest(connection, file_id, revision_id, rendition)?;
    for row in &rows {
        validate_file_encryption_frame(row)?;
        if row.file_id != file_id || row.rendition != rendition {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        layout.admit(
            &row.revision_id,
            row.frame_index,
            row.ciphertext_bytes.len() as u64,
        )?;
    }
    layout.require_complete()?;

    connection.execute(
        "DELETE FROM file_encryption_frames WHERE file_id = ?1 AND rendition = ?2",
        params![file_id, rendition.as_str()],
    )?;
    for row in &rows {
        connection.execute(
            r#"
            INSERT INTO file_encryption_frames (
              file_id,
              revision_id,
              rendition,
              frame_index,
              ciphertext_bytes,
              created_at_unix_ms,
              updated_at_unix_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
            params![
                &row.file_id,
                &row.revision_id,
                row.rendition.as_str(),
                to_i64(row.frame_index, crate::StoreNumericField::FilesEncryptionFrameSqlReplaceFileEncryptionFramesInConnectionWriteRowFrameIndex)?,
                &row.ciphertext_bytes,
                to_i64(now_unix_ms, crate::StoreNumericField::FilesEncryptionFrameSqlReplaceFileEncryptionFramesInConnectionWriteNowUnixMs)?,
                to_i64(now_unix_ms, crate::StoreNumericField::FilesEncryptionFrameSqlReplaceFileEncryptionFramesInConnectionWriteNowUnixMsStep2)?,
            ],
        )?;
    }

    Ok(rows
        .into_iter()
        .map(|row| StoredFileEncryptionFrame {
            file_id: row.file_id,
            revision_id: row.revision_id,
            rendition: row.rendition,
            frame_index: row.frame_index,
            ciphertext_bytes: row.ciphertext_bytes,
            created_at_unix_ms: now_unix_ms,
            updated_at_unix_ms: now_unix_ms,
        })
        .collect())
}

struct RenditionFrameLayout<'a> {
    revision_id: &'a str,
    plaintext_size_bytes: u64,
    frame_count: u64,
    admitted_frames: u64,
}

impl<'a> RenditionFrameLayout<'a> {
    fn for_manifest(
        connection: &Connection,
        file_id: &str,
        revision_id: &'a str,
        rendition: FileRevisionRendition,
    ) -> Result<Self, StoreError> {
        let manifest =
            super::manifest_sql::load_file_manifest_row_from_connection(connection, file_id)?
                .ok_or(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                })?;
        let (plaintext_size_bytes, frame_count) = match rendition {
            FileRevisionRendition::Original => (
                manifest.plaintext_size_bytes,
                manifest.encryption_frame_count,
            ),
            FileRevisionRendition::Preview => (
                manifest
                    .preview
                    .as_ref()
                    .ok_or(StoreError::InvalidFileMaterializationState {
                        cause: crate::StoreFileMaterializationCause::Direct,
                    })?
                    .plaintext_size_bytes,
                1,
            ),
        };
        if manifest.revision_id != revision_id {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        Ok(Self {
            revision_id,
            plaintext_size_bytes,
            frame_count,
            admitted_frames: 0,
        })
    }

    fn admit(
        &mut self,
        revision_id: &str,
        frame_index: u64,
        ciphertext_size_bytes: u64,
    ) -> Result<(), StoreError> {
        let (_, _, expected_record_size_bytes) =
            file_encryption_record_layout(self.plaintext_size_bytes, self.admitted_frames).ok_or(
                StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                },
            )?;
        if revision_id != self.revision_id
            || frame_index != self.admitted_frames
            || ciphertext_size_bytes != expected_record_size_bytes
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        self.admitted_frames += 1;
        Ok(())
    }

    fn require_complete(&self) -> Result<(), StoreError> {
        if self.admitted_frames == 0 || self.admitted_frames != self.frame_count {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        Ok(())
    }
}

const FILE_INGEST_STAGING_ID_PREFIX: &str = "ingest-staging-";
const FILE_INGEST_STAGING_ID_BYTES: usize = 64;

pub fn file_ingest_staging_id(entropy: &str) -> Result<String, StoreError> {
    let suffix = entropy
        .get(..FILE_INGEST_STAGING_ID_BYTES - FILE_INGEST_STAGING_ID_PREFIX.len())
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    let staging_id = format!("{FILE_INGEST_STAGING_ID_PREFIX}{suffix}");
    validate_file_ingest_staging_id(&staging_id)?;
    Ok(staging_id)
}

fn validate_file_ingest_staging_id(staging_id: &str) -> Result<(), StoreError> {
    validate_file_id(staging_id)?;
    if !staging_id.starts_with(FILE_INGEST_STAGING_ID_PREFIX)
        || staging_id.len() != FILE_INGEST_STAGING_ID_BYTES
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn stage_file_encryption_frame_to_connection(
    connection: &Connection,
    row: &NewFileEncryptionFrame,
) -> Result<(), StoreError> {
    validate_file_ingest_staging_id(&row.file_id)?;
    validate_file_encryption_frame(row)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesEncryptionFrameSqlStageFileEncryptionFrameToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO file_encryption_frames (
          file_id,
          revision_id,
          rendition,
          frame_index,
          ciphertext_bytes,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
        params![
            &row.file_id,
            &row.revision_id,
            row.rendition.as_str(),
            to_i64(row.frame_index, crate::StoreNumericField::FilesEncryptionFrameSqlStageFileEncryptionFrameToConnectionWriteRowFrameIndex)?,
            &row.ciphertext_bytes,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesEncryptionFrameSqlStageFileEncryptionFrameToConnectionWriteNowUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesEncryptionFrameSqlStageFileEncryptionFrameToConnectionWriteNowUnixMsStep2)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn discard_staged_file_encryption_frames_to_connection(
    connection: &Connection,
    staging_id: &str,
) -> Result<(), StoreError> {
    validate_file_ingest_staging_id(staging_id)?;
    connection.execute(
        "DELETE FROM file_encryption_frames WHERE file_id = ?1",
        params![staging_id],
    )?;
    Ok(())
}

pub(crate) fn discard_abandoned_file_ingest_staging_to_connection(
    connection: &Connection,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM file_encryption_frames WHERE file_id GLOB ?1",
        params![format!("{FILE_INGEST_STAGING_ID_PREFIX}*")],
    )?;
    Ok(())
}

pub(crate) fn adopt_staged_file_encryption_frames_in_connection(
    connection: &Connection,
    staging_id: &str,
    file_id: &str,
    revision_id: &str,
    renditions: &[FileRevisionRendition],
) -> Result<(), StoreError> {
    validate_file_ingest_staging_id(staging_id)?;
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    for rendition in renditions {
        let mut layout =
            RenditionFrameLayout::for_manifest(connection, file_id, revision_id, *rendition)?;
        let mut statement = connection.prepare(
            r#"
            SELECT revision_id, frame_index, length(ciphertext_bytes)
            FROM file_encryption_frames
            WHERE file_id = ?1 AND rendition = ?2
            ORDER BY frame_index
            "#,
        )?;
        let mut rows = statement.query(params![staging_id, rendition.as_str()])?;
        while let Some(row) = rows.next()? {
            let staged_revision_id: String = row.get(0)?;
            layout.admit(
                &staged_revision_id,
                from_i64(row.get(1)?, crate::StoreNumericField::FilesEncryptionFrameSqlAdoptStagedFileEncryptionFramesInConnectionReadColumn1)?,
                from_i64(row.get(2)?, crate::StoreNumericField::FilesEncryptionFrameSqlAdoptStagedFileEncryptionFramesInConnectionReadColumn2)?,
            )?;
        }
        layout.require_complete()?;
        connection.execute(
            "UPDATE file_encryption_frames SET file_id = ?1 WHERE file_id = ?2 AND rendition = ?3",
            params![file_id, staging_id, rendition.as_str()],
        )?;
    }
    let unadopted = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM file_encryption_frames WHERE file_id = ?1)",
        params![staging_id],
        |row| row.get::<_, bool>(0),
    )?;
    if unadopted {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn load_file_encryption_frame_from_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
    frame_index: u64,
) -> Result<Option<StoredFileEncryptionFrame>, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT file_id, revision_id, frame_index, ciphertext_bytes,
          created_at_unix_ms, updated_at_unix_ms
        FROM file_encryption_frames
        WHERE file_id = ?1 AND revision_id = ?2 AND rendition = ?3 AND frame_index = ?4
        "#,
    )?;
    let mut rows = statement.query(params![
        file_id,
        revision_id,
        rendition.as_str(),
        to_i64(
            frame_index,
            crate::StoreNumericField::FilesEncryptionFrameSqlLoadFileEncryptionFrameFromConnectionWriteRowFrameIndex
        )?
    ])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let stored = StoredFileEncryptionFrame {
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        rendition,
        frame_index: from_i64(
            row.get("frame_index")?,
            crate::StoreNumericField::FilesEncryptionFrameSqlLoadFileEncryptionFrameFromConnectionReadFrameIndex,
        )?,
        ciphertext_bytes: row.get("ciphertext_bytes")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesEncryptionFrameSqlLoadFileEncryptionFrameFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesEncryptionFrameSqlLoadFileEncryptionFrameFromConnectionReadUpdatedAtUnixMs,
        )?,
    };
    validate_stored_file_encryption_frame(&stored)?;
    Ok(Some(stored))
}

pub(crate) fn file_revision_ciphertext_size_from_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
) -> Result<Option<u64>, StoreError> {
    let (frame_count, ciphertext_size_bytes) =
        file_revision_encryption_frame_summary(connection, file_id, revision_id, rendition)?;
    Ok((frame_count > 0).then_some(ciphertext_size_bytes))
}

pub(crate) fn file_revision_encryption_frames_exist_from_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
) -> Result<bool, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM file_encryption_frames WHERE file_id = ?1 AND revision_id = ?2 AND rendition = ?3)",
            params![file_id, revision_id, rendition.as_str()],
            |row| row.get::<_, bool>(0),
        )
        .map_err(Into::into)
}

pub(crate) fn read_file_revision_ciphertext_range_from_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
    ciphertext_offset_bytes: u64,
    length_bytes: u64,
) -> Result<Vec<u8>, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    if length_bytes == 0 || length_bytes > MAX_FILE_CIPHERTEXT_RANGE_BYTES {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let range_end = ciphertext_offset_bytes
        .checked_add(length_bytes)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckCiphertextOffsetBytes, prior_cause: None })?;
    let total_size =
        file_revision_ciphertext_size_from_connection(connection, file_id, revision_id, rendition)?
            .ok_or(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            })?;
    if range_end > total_size {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }

    let capacity = usize::try_from(length_bytes).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckLengthBytes, prior_cause: None })?;
    let mut ciphertext = Vec::with_capacity(capacity);
    let mut current_offset = ciphertext_offset_bytes;
    let mut frame_index = current_offset / FULL_FILE_ENCRYPTION_RECORD_BYTES;
    while current_offset < range_end {
        let frame = load_file_encryption_frame_from_connection(
            connection,
            file_id,
            revision_id,
            rendition,
            frame_index,
        )?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
        let frame_offset_bytes = frame_index
            .checked_mul(FULL_FILE_ENCRYPTION_RECORD_BYTES)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckFrameIndex, prior_cause: None })?;
        let frame_end = frame_offset_bytes
            .checked_add(frame.ciphertext_bytes.len() as u64)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckFrameOffsetBytes, prior_cause: None })?;
        if current_offset < frame_offset_bytes || current_offset >= frame_end {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        let source_start = usize::try_from(current_offset - frame_offset_bytes)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckCurrentOffset, prior_cause: None })?;
        let take_until = range_end.min(frame_end);
        let source_end = usize::try_from(take_until - frame_offset_bytes)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckTakeUntil, prior_cause: None })?;
        ciphertext.extend_from_slice(&frame.ciphertext_bytes[source_start..source_end]);
        current_offset = take_until;
        frame_index = frame_index.checked_add(1).ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesEncryptionFrameSqlReadFileRevisionCiphertextRangeFromConnectionCheckFrameIndex2, prior_cause: None })?;
    }
    Ok(ciphertext)
}

pub(crate) fn file_revision_encryption_frame_summary(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    rendition: FileRevisionRendition,
) -> Result<(u64, u64), StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    let (frame_count, ciphertext_size_bytes) = connection.query_row(
        r#"
        SELECT COUNT(*), COALESCE(SUM(length(ciphertext_bytes)), 0)
        FROM file_encryption_frames
        WHERE file_id = ?1 AND revision_id = ?2 AND rendition = ?3
        "#,
        params![file_id, revision_id, rendition.as_str()],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    )?;
    Ok((from_i64(frame_count, crate::StoreNumericField::FilesEncryptionFrameSqlFileRevisionEncryptionFrameSummaryReadFrameCount)?, from_i64(ciphertext_size_bytes, crate::StoreNumericField::FilesEncryptionFrameSqlFileRevisionEncryptionFrameSummaryReadCiphertextSizeBytes)?))
}
