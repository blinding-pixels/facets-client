use rusqlite::{params, Connection};

use crate::{
    from_i64, to_i64, validate_file_id, validate_file_journal, validate_stored_file_journal,
    FileJournalStage, FileOperationKind, NewFileMaterializationJournal, StoreError,
    StoredFileMaterializationJournal,
};

pub(crate) fn upsert_file_materialization_journal_to_connection(
    connection: &mut Connection,
    journal: NewFileMaterializationJournal,
) -> Result<StoredFileMaterializationJournal, StoreError> {
    let transaction = connection.transaction()?;
    let previous =
        load_file_materialization_journal_from_connection(&transaction, &journal.file_id)?;
    validate_file_journal(&journal, previous.as_ref())?;

    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesFilesJournalUpsertFileMaterializationJournalToConnectionCheckClock, prior_cause: None })?;
    let created_at_unix_ms = previous
        .as_ref()
        .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);
    transaction.execute(
        r#"
        INSERT INTO file_materialization_journal (
          file_id,
          attempt_id,
          revision_id,
          scope_id,
          operation_kind,
          stage,
          staged_relative_path,
          materialized_relative_path,
          plaintext_size_bytes,
          failure_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (
          ?1, ?12, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11
        )
        ON CONFLICT(file_id) DO UPDATE SET
          attempt_id = excluded.attempt_id,
          revision_id = excluded.revision_id,
          scope_id = excluded.scope_id,
          operation_kind = excluded.operation_kind,
          stage = excluded.stage,
          staged_relative_path = excluded.staged_relative_path,
          materialized_relative_path = excluded.materialized_relative_path,
          plaintext_size_bytes = excluded.plaintext_size_bytes,
          failure_reason = excluded.failure_reason,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &journal.file_id,
            &journal.revision_id,
            journal.scope_id.as_str(),
            operation_kind_to_sql(journal.operation_kind),
            journal_stage_to_sql(journal.stage),
            &journal.staged_relative_path,
            &journal.materialized_relative_path,
            journal.plaintext_size_bytes.map(|value| to_i64(value, crate::StoreNumericField::FilesFilesJournalUpsertFileMaterializationJournalToConnectionWriteValue)).transpose()?,
            &journal.failure_reason,
            to_i64(created_at_unix_ms, crate::StoreNumericField::FilesFilesJournalUpsertFileMaterializationJournalToConnectionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesFilesJournalUpsertFileMaterializationJournalToConnectionWriteNowUnixMs)?,
            &journal.attempt_id,
        ],
    )?;
    let stored = load_file_materialization_journal_from_connection(&transaction, &journal.file_id)?
        .ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::FileMaterializationJournalVanishedAfterUpsert,
            )
        })?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_file_materialization_journal_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileMaterializationJournal>, StoreError> {
    validate_file_id(file_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT
          file_id,
          attempt_id,
          revision_id,
          scope_id,
          operation_kind,
          stage,
          staged_relative_path,
          materialized_relative_path,
          plaintext_size_bytes,
          failure_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_materialization_journal
        WHERE file_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    let stored = StoredFileMaterializationJournal {
        file_id: row.get("file_id")?,
        attempt_id: row.get("attempt_id")?,
        revision_id: row.get("revision_id")?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        operation_kind: operation_kind_from_sql(&row.get::<_, String>("operation_kind")?)?,
        stage: journal_stage_from_sql(&row.get::<_, String>("stage")?)?,
        staged_relative_path: row.get("staged_relative_path")?,
        materialized_relative_path: row.get("materialized_relative_path")?,
        plaintext_size_bytes: row
            .get::<_, Option<i64>>("plaintext_size_bytes")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::FilesFilesJournalLoadFileMaterializationJournalFromConnectionReadValue,
                )
            })
            .transpose()?,
        failure_reason: row.get("failure_reason")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesFilesJournalLoadFileMaterializationJournalFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesFilesJournalLoadFileMaterializationJournalFromConnectionReadUpdatedAtUnixMs,
        )?,
    };
    validate_stored_file_journal(&stored)?;
    Ok(Some(stored))
}

pub(crate) fn list_file_materialization_journals_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileMaterializationJournal>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT file_id
        FROM file_materialization_journal
        ORDER BY file_id ASC
        "#,
    )?;
    let mut rows = statement.query([])?;
    let mut file_ids = Vec::new();
    while let Some(row) = rows.next()? {
        file_ids.push(row.get::<_, String>(0)?);
    }

    file_ids
        .into_iter()
        .map(|file_id| {
            load_file_materialization_journal_from_connection(connection, &file_id)?.ok_or({
                StoreError::InvariantViolation(
                    crate::StoreInvariantFailure::FileMaterializationJournalMissingDuringList,
                )
            })
        })
        .collect()
}

pub(crate) fn delete_file_materialization_journal_from_connection(
    connection: &mut Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    connection.execute(
        "DELETE FROM file_materialization_journal WHERE file_id = ?1",
        params![file_id],
    )?;
    Ok(())
}

pub(crate) fn delete_file_materialization_journal_attempt_from_connection(
    connection: &mut Connection,
    file_id: &str,
    attempt_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    connection.execute(
        "DELETE FROM file_materialization_journal WHERE file_id = ?1 AND attempt_id = ?2",
        params![file_id, attempt_id],
    )?;
    Ok(())
}

pub(crate) fn operation_kind_to_sql(kind: FileOperationKind) -> &'static str {
    match kind {
        FileOperationKind::Download => "download",
    }
}

pub(crate) fn operation_kind_from_sql(value: &str) -> Result<FileOperationKind, StoreError> {
    match value {
        "download" => Ok(FileOperationKind::Download),
        _ => Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        }),
    }
}

pub(crate) fn journal_stage_to_sql(stage: FileJournalStage) -> &'static str {
    match stage {
        FileJournalStage::Requested => "requested",
        FileJournalStage::LeaseAcquired => "lease_acquired",
        FileJournalStage::FetchingCiphertext => "fetching_ciphertext",
        FileJournalStage::Verifying => "verifying",
        FileJournalStage::Materializing => "materializing",
        FileJournalStage::Materialized => "materialized",
        FileJournalStage::Evicting => "evicting",
        FileJournalStage::Failed => "failed",
    }
}

pub(crate) fn journal_stage_from_sql(value: &str) -> Result<FileJournalStage, StoreError> {
    match value {
        "requested" => Ok(FileJournalStage::Requested),
        "lease_acquired" => Ok(FileJournalStage::LeaseAcquired),
        "fetching_ciphertext" => Ok(FileJournalStage::FetchingCiphertext),
        "verifying" => Ok(FileJournalStage::Verifying),
        "materializing" => Ok(FileJournalStage::Materializing),
        "materialized" => Ok(FileJournalStage::Materialized),
        "evicting" => Ok(FileJournalStage::Evicting),
        "failed" => Ok(FileJournalStage::Failed),
        _ => Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        }),
    }
}
