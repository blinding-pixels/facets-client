use rusqlite::{params, Connection};

use crate::{
    from_i64, to_i64, validate_file_id, validate_file_metadata, validate_stored_file_metadata,
    FileMaterializationState, NewFileMetadata, StoreError, StoredFileMetadata,
};

pub(crate) fn upsert_file_metadata_to_connection(
    connection: &mut Connection,
    metadata: NewFileMetadata,
) -> Result<StoredFileMetadata, StoreError> {
    let transaction = connection.transaction()?;
    let stored = upsert_file_metadata_in_connection(
        &transaction,
        metadata,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_file_metadata_in_connection(
    connection: &Connection,
    metadata: NewFileMetadata,
    now_unix_ms: u64,
) -> Result<StoredFileMetadata, StoreError> {
    validate_file_metadata(&metadata)?;
    let created_at_unix_ms = load_file_metadata_from_connection(connection, &metadata.file_id)?
        .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);

    connection.execute(
        r#"
        INSERT INTO file_materialization_metadata (
          file_id,
          revision_id,
          scope_id,
          declared_media_type,
          extension_hint,
          materialization_state,
          plaintext_size_bytes,
          materialization_digest_sha256,
          materialized_relative_path,
          materialization_generation,
          stale_after_unix_ms,
          revoked_at_unix_ms,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (
          ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14
        )
        ON CONFLICT(file_id) DO UPDATE SET
          revision_id = excluded.revision_id,
          scope_id = excluded.scope_id,
          declared_media_type = excluded.declared_media_type,
          extension_hint = excluded.extension_hint,
          materialization_state = excluded.materialization_state,
          plaintext_size_bytes = excluded.plaintext_size_bytes,
          materialization_digest_sha256 = excluded.materialization_digest_sha256,
          materialized_relative_path = excluded.materialized_relative_path,
          materialization_generation = excluded.materialization_generation,
          stale_after_unix_ms = excluded.stale_after_unix_ms,
          revoked_at_unix_ms = excluded.revoked_at_unix_ms,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &metadata.file_id,
            &metadata.revision_id,
            metadata.scope_id.as_str(),
            &metadata.declared_media_type,
            &metadata.extension_hint,
            materialization_state_to_sql(metadata.materialization_state),
            metadata.plaintext_size_bytes.map(|value| to_i64(value, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteValue)).transpose()?,
            &metadata.materialization_digest_sha256,
            &metadata.materialized_relative_path,
            to_i64(metadata.materialization_generation, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteMetadataMaterializationGeneration)?,
            metadata.stale_after_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteValue2)).transpose()?,
            metadata.revoked_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteValue3)).transpose()?,
            to_i64(created_at_unix_ms, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesFilesMetadataUpsertFileMetadataInConnectionWriteNowUnixMs)?,
        ],
    )?;
    load_file_metadata_from_connection(connection, &metadata.file_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileMetadataVanishedAfterUpsert,
        )
    })
}

pub(crate) fn load_file_metadata_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileMetadata>, StoreError> {
    validate_file_id(file_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT
          file_id,
          revision_id,
          scope_id,
          declared_media_type,
          extension_hint,
          materialization_state,
          plaintext_size_bytes,
          materialization_digest_sha256,
          materialized_relative_path,
          materialization_generation,
          stale_after_unix_ms,
          revoked_at_unix_ms,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_materialization_metadata
        WHERE file_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    let stored = StoredFileMetadata {
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        declared_media_type: row.get("declared_media_type")?,
        extension_hint: row.get("extension_hint")?,
        materialization_state: materialization_state_from_sql(
            &row.get::<_, String>("materialization_state")?,
        )?,
        plaintext_size_bytes: row
            .get::<_, Option<i64>>("plaintext_size_bytes")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadValue,
                )
            })
            .transpose()?,
        materialization_digest_sha256: row.get("materialization_digest_sha256")?,
        materialized_relative_path: row.get("materialized_relative_path")?,
        materialization_generation: from_i64(
            row.get("materialization_generation")?,
            crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadMaterializationGeneration,
        )?,
        stale_after_unix_ms: row
            .get::<_, Option<i64>>("stale_after_unix_ms")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadValueStep2,
                )
            })
            .transpose()?,
        revoked_at_unix_ms: row
            .get::<_, Option<i64>>("revoked_at_unix_ms")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadValueStep3,
                )
            })
            .transpose()?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesFilesMetadataLoadFileMetadataFromConnectionReadUpdatedAtUnixMs,
        )?,
    };
    validate_stored_file_metadata(&stored)?;
    Ok(Some(stored))
}

pub(crate) fn list_file_metadata_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileMetadata>, StoreError> {
    super::authority_sql::list_file_records_from_connection(
        connection,
        r#"
        SELECT file_id
        FROM file_materialization_metadata
        ORDER BY file_id ASC
        "#,
        load_file_metadata_from_connection,
        crate::StoreInvariantFailure::FileMetadataMissingDuringList,
    )
}

pub(crate) fn delete_file_metadata_from_connection(
    connection: &mut Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    connection.execute(
        "DELETE FROM file_materialization_metadata WHERE file_id = ?1",
        params![file_id],
    )?;
    Ok(())
}

pub(crate) fn materialization_state_to_sql(state: FileMaterializationState) -> &'static str {
    match state {
        FileMaterializationState::NotMaterialized => "not_materialized",
        FileMaterializationState::Materialized => "materialized",
        FileMaterializationState::EvictionPending => "eviction_pending",
        FileMaterializationState::Revoked => "revoked",
    }
}

pub(crate) fn materialization_state_from_sql(
    value: &str,
) -> Result<FileMaterializationState, StoreError> {
    match value {
        "not_materialized" => Ok(FileMaterializationState::NotMaterialized),
        "materialized" => Ok(FileMaterializationState::Materialized),
        "eviction_pending" => Ok(FileMaterializationState::EvictionPending),
        "revoked" => Ok(FileMaterializationState::Revoked),
        _ => Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        }),
    }
}
